//! The interactive color picker. crossterm raw-mode, redraw on key event, exit
//! on enter (commit) or esc/q (cancel). 8 rows total: 7 colors + "(none)".

use crate::color::Color;
use crate::store;
use anyhow::Result;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color as CtColor, Print, ResetColor, SetForegroundColor},
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen,
    },
};
use std::io::{self, Write};

/// A row in the picker list. `None` = the "(none)" entry which clears the color.
#[derive(Clone, Copy)]
struct Row {
    color: Option<Color>,
}

const PIP: &str = "\u{25CF}"; // ●
const EMPTY: &str = "\u{25CB}"; // ○

/// Run the picker. Returns the user's final choice (or `None` if cancelled).
/// Actually writes/clears the file as well; the return value is just for the
/// caller's logging.
pub fn pick(session_id: &str) -> Result<Outcome> {
    let initial = store::read(session_id).ok().flatten();
    let rows: Vec<Row> = Color::ALL
        .iter()
        .map(|c| Row { color: Some(*c) })
        .chain(std::iter::once(Row { color: None }))
        .collect();

    let mut selected = match initial {
        Some(c) => Color::ALL.iter().position(|x| *x == c).unwrap_or(rows.len() - 1),
        None => rows.len() - 1, // (none) row
    };

    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?;
    execute!(stdout, EnterAlternateScreen, cursor::Hide)?;

    let outcome = loop {
        draw(&mut stdout, session_id, &rows, selected, initial)?;

        let evt = match event::read() {
            Ok(e) => e,
            Err(_) => continue,
        };
        let Event::Key(key) = evt else { continue };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        // Ctrl-C is a universal "cancel" even in raw mode.
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            break Outcome::Cancelled;
        }

        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => break Outcome::Cancelled,
            KeyCode::Down | KeyCode::Char('j') => {
                selected = (selected + 1) % rows.len();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                selected = (selected + rows.len() - 1) % rows.len();
            }
            KeyCode::Home => selected = 0,
            KeyCode::End => selected = rows.len() - 1,
            KeyCode::Enter => {
                let row = rows[selected];
                match row.color {
                    Some(c) => {
                        store::write(session_id, c)?;
                        break Outcome::Set(c);
                    }
                    None => {
                        store::clear(session_id)?;
                        break Outcome::Cleared;
                    }
                }
            }
            _ => {}
        }
    };

    execute!(stdout, cursor::Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    Ok(outcome)
}

/// What pick() did. Useful if the caller wants to print a transient confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Set(Color),
    Cleared,
    Cancelled,
}

fn draw<W: Write>(
    out: &mut W,
    session_id: &str,
    rows: &[Row],
    selected: usize,
    initial: Option<Color>,
) -> Result<()> {
    queue!(out, Clear(ClearType::All), cursor::MoveTo(0, 0))?;

    // ── header ──────────────────────────────────────────────────────────
    let short = short_id(session_id);
    let title = format!("  tend-color · session {short}");
    queue!(
        out,
        SetForegroundColor(CtColor::Rgb { r: 0xAB, g: 0xB2, b: 0xBF }),
        Print(&title),
        ResetColor,
        cursor::MoveToNextLine(2),
    )?;

    // ── rows ────────────────────────────────────────────────────────────
    let dim = CtColor::Rgb { r: 0x82, g: 0x88, b: 0x96 };
    let cursor_fg = CtColor::Rgb { r: 0xE5, g: 0xC0, b: 0x7B }; // amber

    for (i, row) in rows.iter().enumerate() {
        let is_sel = i == selected;
        let arrow = if is_sel { "▸ " } else { "  " };

        queue!(out, cursor::MoveToColumn(2))?;
        if is_sel {
            queue!(out, SetForegroundColor(cursor_fg), Print(arrow), ResetColor)?;
        } else {
            queue!(out, Print(arrow))?;
        }

        match row.color {
            Some(c) => {
                let (r, g, b) = c.rgb();
                queue!(
                    out,
                    SetForegroundColor(CtColor::Rgb { r, g, b }),
                    Print(PIP),
                    ResetColor,
                    Print(" "),
                )?;
                let label = c.name();
                if is_sel {
                    queue!(
                        out,
                        SetForegroundColor(cursor_fg),
                        Print(label),
                        ResetColor,
                    )?;
                } else {
                    queue!(out, Print(label))?;
                }
                if Some(c) == initial {
                    queue!(
                        out,
                        SetForegroundColor(dim),
                        Print("   (current)"),
                        ResetColor,
                    )?;
                }
            }
            None => {
                queue!(
                    out,
                    SetForegroundColor(dim),
                    Print(EMPTY),
                    Print(" (none)"),
                    ResetColor,
                )?;
                if initial.is_none() {
                    queue!(
                        out,
                        SetForegroundColor(dim),
                        Print("   (current)"),
                        ResetColor,
                    )?;
                }
            }
        }
        queue!(out, cursor::MoveToNextLine(1))?;
    }

    // ── footer ──────────────────────────────────────────────────────────
    queue!(
        out,
        cursor::MoveToNextLine(1),
        cursor::MoveToColumn(2),
        SetForegroundColor(dim),
        Print("  \u{2191}/\u{2193}  select   enter  confirm   esc  cancel"),
        ResetColor,
    )?;

    out.flush()?;
    Ok(())
}

/// Show the leading + trailing chunks of a long session UUID so the user can
/// confirm at a glance which row they're tagging.
fn short_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 14 {
        return id.to_string();
    }
    let head: String = chars.iter().take(8).collect();
    let tail: String = chars.iter().rev().take(4).collect::<String>().chars().rev().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_id_passes_through_short_ids() {
        assert_eq!(short_id("abc"), "abc");
        assert_eq!(short_id("12345678901234"), "12345678901234"); // 14 — boundary
    }

    #[test]
    fn short_id_truncates_long_uuids() {
        let id = "9c2a4b7e-1234-5678-9abc-def012345678";
        let out = short_id(id);
        assert!(out.starts_with("9c2a4b7e"));
        assert!(out.ends_with("5678"));
        assert!(out.contains('…'));
    }
}
