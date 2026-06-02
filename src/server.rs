//! TCP server — listens on 127.0.0.1:62957 and forwards parsed
//! `Notification` messages to the GUI thread via a tokio watch channel.
//!
//! Protocol: newline-delimited JSON.  Every connected client can send one
//! or more messages; the connection closes after any parse error.
//!
//! Example clients (see scripts/notify.sh and scripts/notify.py):
//!   echo '{"status":"running"}' | nc localhost 62957
//!   echo '{"source":"hermes","status":"error"}' | nc localhost 62957

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use crate::state::Notification;

pub const PORT: u16 = 62957;

/// Spawn the server task.  Returns a channel receiver; every parsed
/// `Notification` is sent on this channel.
pub async fn spawn() -> mpsc::UnboundedReceiver<Notification> {
    let (tx, rx) = mpsc::unbounded_channel::<Notification>();

    let addr = format!("127.0.0.1:{PORT}");
    let listener = TcpListener::bind(&addr)
        .await
        .expect("claudelight: cannot bind TCP port – is another instance already running?");

    eprintln!("[claudelight] listening on {addr}");

    tokio::spawn(async move {
        loop {
            let Ok((socket, _peer)) = listener.accept().await else { continue };
            let tx = tx.clone();

            tokio::spawn(async move {
                let reader = BufReader::new(socket);
                let mut lines = reader.lines();

                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }

                    // Accept plain-text shortcuts as well as full JSON.
                    // e.g.  "running"  →  {"status":"running"}
                    let json = if trimmed.starts_with('{') {
                        trimmed.to_owned()
                    } else {
                        format!(r#"{{"status":"{trimmed}"}}"#)
                    };

                    match serde_json::from_str::<Notification>(&json) {
                        Ok(n)  => { let _ = tx.send(n); }
                        Err(e) => eprintln!("[claudelight] bad message: {e}"),
                    }
                }
            });
        }
    });

    rx
}
