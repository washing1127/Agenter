//! Application state — tracks status per source and derives the aggregate
//! display state.
//!
//! Any number of named "sources" can push updates concurrently (claude-code,
//! hermes, a remote SSH session, etc.).  The displayed traffic-light colour
//! reflects the *most urgent* status across all active sources.

use std::collections::HashMap;
use std::time::Instant;

use serde::Deserialize;

// ── Wire protocol ──────────────────────────────────────────────────────────────

/// JSON message sent by any client (notify.sh / notify.py / curl / etc.)
/// All fields except `status` are optional.
///
/// Example:
///   {"source":"claude-code","status":"running"}
///   {"source":"hermes","status":"error","msg":"connection lost"}
///   {"status":"idle"}                       ← clears the default source
#[derive(Deserialize, Debug)]
pub struct Notification {
    /// Which tool is sending this update.  Defaults to `"default"`.
    #[serde(default = "default_source")]
    pub source: String,

    /// One of: running, waiting, notification, success, error, idle
    pub status: String,

    /// Optional human-readable note (not currently displayed, reserved for
    /// future tooltip / log use).
    #[serde(default)]
    #[allow(dead_code)] // reserved for future tooltip / log display
    pub msg: Option<String>,
}

fn default_source() -> String {
    "default".into()
}

// ── Status enum ────────────────────────────────────────────────────────────────

/// Priority order (high → low): Error > Waiting > Running > Success > Idle
#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Idle,
    Running,
    Waiting,  // needs user attention; yellow blink
    Success,  // task finished OK
    Error,    // something went wrong
}

impl Status {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().trim() {
            "running"                   => Status::Running,
            "waiting" | "notification" => Status::Waiting,
            "success"                   => Status::Success,
            "error"                     => Status::Error,
            _                           => Status::Idle,
        }
    }

    pub fn priority(&self) -> u8 {
        match self {
            Status::Error   => 4,
            Status::Waiting => 3,
            Status::Running => 2,
            Status::Success => 1,
            Status::Idle    => 0,
        }
    }

    pub fn auto_clear(&self) -> Option<std::time::Duration> {
        None  // user dismisses manually by clicking
    }
}

// ── Per-source record ─────────────────────────────────────────────────────────

struct Record {
    status:   Status,
    set_at:   Instant,
}

impl Record {
    fn is_expired(&self) -> bool {
        self.status
            .auto_clear()
            .map(|d| self.set_at.elapsed() > d)
            .unwrap_or(false)
    }
}

// ── AppState ──────────────────────────────────────────────────────────────────

pub struct AppState {
    sources: HashMap<String, Record>,
}

impl AppState {
    pub fn new() -> Self {
        Self { sources: HashMap::new() }
    }

    /// Process an incoming notification.
    pub fn apply(&mut self, n: Notification) {
        let status = Status::from_str(&n.status);
        if status == Status::Idle {
            self.sources.remove(&n.source);
        } else {
            self.sources.insert(n.source, Record { status, set_at: Instant::now() });
        }
    }

    /// Expire any records whose auto-clear window has passed.
    /// Returns `true` if anything changed (caller should redraw).
    pub fn tick_expirations(&mut self) -> bool {
        let before = self.sources.len();
        self.sources.retain(|_, r| !r.is_expired());
        self.sources.len() != before
    }

    /// The single status to display, derived from all active sources.
    pub fn effective(&self) -> Status {
        self.sources
            .values()
            .map(|r| &r.status)
            .max_by_key(|s| s.priority())
            .cloned()
            .unwrap_or(Status::Idle)
    }

    /// Time until the next auto-clear fires (for scheduling the next tick).
    pub fn next_expiry(&self) -> Option<Instant> {
        self.sources
            .values()
            .filter_map(|r| r.status.auto_clear().map(|d| r.set_at + d))
            .min()
    }
}
