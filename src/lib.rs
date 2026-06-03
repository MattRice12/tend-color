//! Library entry point shared by both binaries (`tend-color`,
//! `tend-action-color`). The picker UI, the on-disk file convention, and the
//! describe handshake all live here. The bin targets are thin wrappers.

pub mod color;
pub mod store;
pub mod tui;

pub use color::Color;
pub use tui::Outcome;

use anyhow::{anyhow, Result};

/// One-line `--tend-describe` JSON. See tend's Extensions README for the
/// contract. Printed verbatim to stdout.
pub const DESCRIBE_JSON: &str = "{\"name\":\"Color\",\"key\":\"C\"}";

/// Main entry point. Both `tend-color` and `tend-action-color` call this.
///
/// Resolution order for the session ID:
///   1. `TEND_SESSION_ID` env var (set by tend)
///   2. First positional CLI arg
pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `--tend-describe` is the discovery handshake tend uses on first scan.
    // Print one JSON line to stdout and exit 0. Match tend-ship's behavior: this
    // must NEVER block on stdin or take meaningful wall-clock time (tend bounds
    // describe calls at 500ms).
    if args.iter().any(|a| a == "--tend-describe") {
        println!("{DESCRIBE_JSON}");
        return Ok(());
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return Ok(());
    }

    let session_id = std::env::var("TEND_SESSION_ID").ok().or_else(|| {
        args.iter()
            .find(|a| !a.starts_with('-'))
            .cloned()
    });
    let session_id = session_id.ok_or_else(|| {
        anyhow!(
            "no session id (set TEND_SESSION_ID or pass it as the first argument)\n\nUsage: tend-color <session-id>"
        )
    })?;

    let outcome = tui::pick(&session_id)?;
    match outcome {
        Outcome::Set(c) => println!("\u{2713} {} set to {}", short_id(&session_id), c),
        Outcome::Cleared => println!("\u{2713} {} color cleared", short_id(&session_id)),
        Outcome::Cancelled => {} // silent — user backed out
    }
    Ok(())
}

fn short_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 14 {
        return id.to_string();
    }
    let head: String = chars.iter().take(8).collect();
    format!("{head}…")
}

fn print_help() {
    println!(
        "tend-color — tag a Claude Code session with a colored pip in tend.

Usage:
  tend-color <session-id>        Open the picker for the given session.
  tend-action-color              Same; reads TEND_SESSION_ID from env (set by tend).

In the picker:
  \u{2191}/\u{2193} or j/k         move
  enter                          confirm
  esc or q                       cancel

Storage:
  ~/.claude/tend-color/<session-id> — one lowercase color name per line.
  Missing file = no pip.

See https://github.com/MattRice12/tend-color for details."
    );
}
