//! Traffic-light renderer using tiny-skia (pure-Rust 2D path library).

use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::state::Status;

// ── Layout ────────────────────────────────────────────────────────────────────

pub const WIN_W: u32 = 60;
pub const WIN_H: u32 = 172;

const CORNER_R: f32  = 13.0;
const LIGHT_D: f32   = 36.0;
const LIGHT_GAP: f32 = 9.0;

// ── Palette ───────────────────────────────────────────────────────────────────

fn c(r: u8, g: u8, b: u8) -> Color { Color::from_rgba8(r, g, b, 255) }
fn ca(r: u8, g: u8, b: u8, a: u8) -> Color { Color::from_rgba8(r, g, b, a) }

fn bg()      -> Color { c(28, 28, 30)       }   // #1C1C1E
fn border()  -> Color { c(58, 58, 60)       }   // #3A3A3C
fn dim()     -> Color { c(44, 44, 46)       }   // #2C2C2E
fn red()     -> Color { c(255, 55, 95)      }   // #FF375F
fn yellow()  -> Color { c(255, 214, 10)     }   // #FFD60A
fn green()   -> Color { c(52, 199, 89)      }   // #34C759
fn red_g()   -> Color { ca(255, 55, 95, 55) }
fn yel_g()   -> Color { ca(255, 214, 10, 55)}
fn grn_g()   -> Color { ca(52, 199, 89, 55) }

// ── Public API ────────────────────────────────────────────────────────────────

/// Render the traffic light into `pixmap`.
/// `blink_on` toggles the yellow light for the Waiting state.
pub fn draw(pixmap: &mut Pixmap, status: &Status, blink_on: bool) {
    let w = pixmap.width()  as f32;
    let h = pixmap.height() as f32;

    pixmap.fill(bg());

    // Outer border, inner background
    rrect(pixmap, 2.0, 2.0, w - 2.0, h - 2.0, CORNER_R,       border());
    rrect(pixmap, 3.5, 3.5, w - 3.5, h - 3.5, CORNER_R - 1.5, bg());

    // Light vertical positions (centred)
    let total = 3.0 * LIGHT_D + 2.0 * LIGHT_GAP;
    let y0    = (h - total) / 2.0 + LIGHT_D / 2.0;
    let cx    = w / 2.0;
    let r     = LIGHT_D / 2.0;
    let ys    = [y0, y0 + LIGHT_D + LIGHT_GAP, y0 + 2.0 * (LIGHT_D + LIGHT_GAP)];

    let (r_on, y_on, g_on) = active_lights(status, blink_on);

    light(pixmap, cx, ys[0], r, r_on, red(),    red_g());
    light(pixmap, cx, ys[1], r, y_on, yellow(),  yel_g());
    light(pixmap, cx, ys[2], r, g_on, green(),   grn_g());
}

// ── Internal helpers ──────────────────────────────────────────────────────────

fn active_lights(status: &Status, blink_on: bool) -> (bool, bool, bool) {
    //                         red    yellow  green
    match status {
        Status::Idle    => (false, false,     false),
        Status::Running => (false, true,      false),
        Status::Success => (false, false,     true),
        Status::Error   => (true,  false,     false),
        Status::Waiting => (false, blink_on,  false),
    }
}

fn light(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, on: bool, color: Color, glow: Color) {
    if on {
        circle(pix, cx, cy, r + 6.0, glow);   // soft halo
        circle(pix, cx, cy, r,       color);
    } else {
        circle(pix, cx, cy, r, dim());
    }
}

fn circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    let Some(path) = PathBuilder::from_circle(cx, cy, r) else { return };
    paint_fill(pix, &path, color);
}

fn rrect(pix: &mut Pixmap, x1: f32, y1: f32, x2: f32, y2: f32, r: f32, color: Color) {
    // Build rounded-rectangle path manually (compatible with all tiny-skia versions).
    let mut pb = PathBuilder::new();
    pb.move_to(x1 + r, y1);
    pb.line_to(x2 - r, y1);
    pb.quad_to(x2, y1, x2, y1 + r);
    pb.line_to(x2, y2 - r);
    pb.quad_to(x2, y2, x2 - r, y2);
    pb.line_to(x1 + r, y2);
    pb.quad_to(x1, y2, x1, y2 - r);
    pb.line_to(x1, y1 + r);
    pb.quad_to(x1, y1, x1 + r, y1);
    pb.close();
    let Some(path) = pb.finish() else { return };
    paint_fill(pix, &path, color);
}

fn paint_fill(pix: &mut Pixmap, path: &tiny_skia::Path, color: Color) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pix.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
}
