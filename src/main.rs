//! claudelight — always-on-top traffic-light status overlay for Claude Code,
//! Hermes, remote terminals, and any other tool that speaks the JSON protocol.
//!
//! Architecture
//! ────────────
//! ┌─────────────────────┐     mpsc channel      ┌──────────────┐
//! │  tokio runtime      │ ──── Notification ───► │  winit loop  │
//! │  (background thread)│                        │  (main thd)  │
//! │  TCP :62957         │                        │  render loop │
//! └─────────────────────┘                        └──────────────┘
//!
//! Clients send newline-delimited JSON to TCP port 62957:
//!   {"source":"claude-code","status":"running"}
//!   {"source":"hermes","status":"error","msg":"lost connection"}
//!
//! Plain-text shortcuts also work:
//!   echo "running" | nc localhost 62957
//!
//! Controls
//!   Drag (left button)   — reposition
//!   Right click          — quit

mod platform;
mod render;
mod server;
mod state;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId, WindowLevel};

use state::{AppState, Status};

// ── Entry point ────────────────────────────────────────────────────────────────

fn main() {
    // Handle --stop: send quit signal to a running instance and exit.
    if std::env::args().any(|a| a == "--stop") {
        use std::io::Write;
        use std::net::TcpStream;
        match TcpStream::connect(("127.0.0.1", server::PORT)) {
            Ok(mut s) => {
                let _ = s.write_all(b"{\"status\":\"quit\"}\n");
                println!("Sent stop signal.");
            }
            Err(_) => eprintln!("claudelight is not running."),
        }
        return;
    }

    // Start the tokio TCP server on a background OS thread.
    let rx = {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let (send, recv) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            rt.block_on(async move {
                let mut rx = server::spawn().await;
                // Bridge tokio channel → std channel (winit loop is sync).
                while let Some(n) = rx.recv().await {
                    let _ = send.send(n);
                }
            });
        });
        recv
    };

    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = App::new(rx);
    event_loop.run_app(&mut app).expect("run");
}

// ── App struct ─────────────────────────────────────────────────────────────────

struct Renderer {
    #[allow(dead_code)] // must be held alive for surface lifetime
    context: Context<Arc<Window>>,
    surface: Surface<Arc<Window>, Arc<Window>>,
}

struct App {
    rx:       std::sync::mpsc::Receiver<state::Notification>,
    app_state: AppState,
    display:  Status,
    blink_on: bool,
    next_blink: Option<Instant>,
    window:   Option<Arc<Window>>,
    renderer: Option<Renderer>,
    // Drag state
    cursor_pos: PhysicalPosition<f64>,   // tracks latest cursor position always
    dragging: bool,
    drag_cursor_start: PhysicalPosition<f64>,
    drag_window_start: PhysicalPosition<i32>,
    // Dismiss: hide until next TCP notification arrives
    dismissed: bool,
}

impl App {
    fn new(rx: std::sync::mpsc::Receiver<state::Notification>) -> Self {
        Self {
            rx,
            app_state: AppState::new(),
            display:   Status::Idle,
            blink_on:  false,
            next_blink: None,
            window:    None,
            renderer:  None,
            cursor_pos:        PhysicalPosition::new(0.0, 0.0),
            dragging:          false,
            drag_cursor_start: PhysicalPosition::new(0.0, 0.0),
            drag_window_start: PhysicalPosition::new(0, 0),
            dismissed:         false,
        }
    }

    fn redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn render(&mut self) {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else { return };
        let size = window.inner_size();
        let (w, h) = (size.width, size.height);
        let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) else { return };

        let _ = renderer.surface.resize(nw, nh);
        let Ok(mut buf) = renderer.surface.buffer_mut() else { return };

        let mut pixmap = Pixmap::new(w, h).unwrap();
        render::draw(&mut pixmap, &self.display, self.blink_on);

        // tiny-skia → softbuffer: RGBA → 0x00RRGGBB
        for (dst, src) in buf.iter_mut().zip(pixmap.pixels()) {
            *dst = (src.red()   as u32) << 16
                 | (src.green() as u32) << 8
                 |  src.blue()  as u32;
        }
        let _ = buf.present();
    }

    fn schedule_next_wake(&self, event_loop: &ActiveEventLoop) {
        // Blink period for Waiting state.
        let blink = if self.display == Status::Waiting {
            Some(Instant::now() + Duration::from_millis(550))
        } else {
            None
        };

        // Expiry of Success/Error auto-clear.
        let expiry = self.app_state.next_expiry();

        let earliest = [blink, expiry].into_iter().flatten().min();

        match earliest {
            Some(t) => event_loop.set_control_flow(ControlFlow::WaitUntil(t)),
            None    => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

// ── ApplicationHandler ─────────────────────────────────────────────────────────

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Position: bottom-right corner of the primary monitor.
        let (screen_w, screen_h) = event_loop
            .primary_monitor()
            .map(|m| {
                let s = m.size();
                (s.width as i32, s.height as i32)
            })
            .unwrap_or((1920, 1080));

        let win_w = render::WIN_W as i32;
        let win_h = render::WIN_H as i32;
        let pos = PhysicalPosition::new(
            screen_w - win_w - 20,
            screen_h - win_h - 64,
        );

        let attrs = Window::default_attributes()
            .with_title("claudelight")
            .with_inner_size(PhysicalSize::new(render::WIN_W, render::WIN_H))
            .with_position(pos)
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(false)
            .with_window_level(WindowLevel::AlwaysOnTop);

        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));

        // Platform-specific enhancements (click-through, no focus, etc.)
        platform::setup(&window);

        let context = Context::new(window.clone()).expect("softbuffer context");
        let surface = Surface::new(&context, window.clone()).expect("softbuffer surface");

        self.window   = Some(window);
        self.renderer = Some(Renderer { context, surface });

        self.redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::RedrawRequested => {
                self.render();
            }

            WindowEvent::CloseRequested => {
                event_loop.exit();
            }

            // ── Drag to reposition ─────────────────────────────────────────
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_pos = position;
                if self.dragging {
                    if let Some(w) = &self.window {
                        let dx = (position.x - self.drag_cursor_start.x) as i32;
                        let dy = (position.y - self.drag_cursor_start.y) as i32;
                        w.set_outer_position(PhysicalPosition::new(
                            self.drag_window_start.x + dx,
                            self.drag_window_start.y + dy,
                        ));
                    }
                }
            }

            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                match state {
                    ElementState::Pressed => {
                        eprintln!("[claudelight] press at ({:.0},{:.0})",
                            self.cursor_pos.x, self.cursor_pos.y);
                        self.dragging          = true;
                        self.drag_cursor_start = self.cursor_pos;
                        if let Some(w) = &self.window {
                            self.drag_window_start =
                                w.outer_position().unwrap_or_default().cast();
                        }
                    }
                    ElementState::Released => {
                        let dx = self.cursor_pos.x - self.drag_cursor_start.x;
                        let dy = self.cursor_pos.y - self.drag_cursor_start.y;
                        let moved = (dx * dx + dy * dy).sqrt();
                        self.dragging = false;
                        eprintln!("[claudelight] release: moved={:.1} dismissed={}",
                            moved, self.dismissed);
                        if moved < 5.0 && !self.dismissed {
                            self.dismissed = true;
                            eprintln!("[claudelight] hiding window");
                            if let Some(w) = &self.window {
                                w.set_visible(false);
                            }
                        }
                    }
                }
            }

            // ── Right-click to quit ────────────────────────────────────────
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Right,
                ..
            } => {
                event_loop.exit();
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let mut changed = false;

        // Drain all pending status updates from the TCP server thread.
        while let Ok(n) = self.rx.try_recv() {
            if n.status == "quit" {
                event_loop.exit();
                return;
            }
            // Any new notification un-dismisses the window.
            if self.dismissed {
                self.dismissed = false;
                if let Some(w) = &self.window {
                    w.set_visible(true);
                }
            }
            self.app_state.apply(n);
            changed = true;
        }

        // Expire timed-out statuses (Success after 5 s, Error after 10 s).
        if self.app_state.tick_expirations() {
            changed = true;
        }

        // Update displayed status.
        let effective = self.app_state.effective();
        if effective != self.display {
            self.display = effective;
            self.blink_on = true;
            changed = true;
        }

        // Toggle blink for Waiting state.
        if self.display == Status::Waiting {
            let now = Instant::now();
            if self.next_blink.map(|t| now >= t).unwrap_or(true) {
                self.blink_on = !self.blink_on;
                self.next_blink = Some(now + Duration::from_millis(550));
                changed = true;
            }
        } else {
            self.next_blink = None;
        }

        if changed {
            self.redraw();
        }

        self.schedule_next_wake(event_loop);
    }
}
