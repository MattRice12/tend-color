# tend-color — Design

Status: Draft (2026-06-03)
Owner: Matt Rice <matt.rice@kin.com>

## Purpose

Tag a [tend](https://github.com/jah2488/tend) session with a manually-chosen
color. tend then renders a small colored pip (`●`) before the session's name
in the list, so you can mark "this one's important", "this one's blocked on
me", "this one's done", etc., at a glance — in addition to tend's existing
state-driven coloring of the left rule.

The color is **session-ID-tied**: starting a fresh `claude` invocation in
the same directory begins uncolored. Each colored session is one tiny file
on disk; stale entries are garbage-collected when tend enumerates sessions.

## Architecture

The work splits cleanly into two parts:

1. **A file convention** under `~/.claude/tend-color/<session-id>` containing
   one lowercase color name (`red`/`orange`/`yellow`/`green`/`blue`/`purple`/
   `gray`). Missing file → no pip. This is a contract anything can read and
   write.

2. **Two readers**:
   - **tend itself** (patched upstream) reads the file for each enumerated
     session and renders the pip.
   - **tend-color** (this project) is a tend extension that exposes the
     color picker UI.

Framing matters: the upstream tend change is a *file convention* tend
gains the ability to display, not a coupling to tend-color. Anything (a
script, another extension, the user's editor) can write the same file and
the pip appears. tend-color is just the first writer with a real UX.

## CLI

```
tend-color [SESSION_ID]
tend-action-color           # reads TEND_SESSION_ID from env, set by tend
```

Both binaries are built from the same `tend_color::run()` entry point and
behave identically — they only differ in name (`tend-action-color` is the
discovery name tend looks for on `PATH`).

Resolution order for the session ID:

1. `TEND_SESSION_ID` env var (set by tend when invoking via the action menu)
2. Positional `SESSION_ID` arg

If neither is set, exit 2 with usage.

### `--tend-describe`

```json
{"name":"Color","key":"C"}
```

No `when` filter — the pip is meaningful for every kind of session.

## TUI

When invoked with a session ID, opens a small crossterm raw-mode TUI:

```
  tend-color · session <session-id-short>

  ● red
  ● orange
  ▸ ● yellow           ← current selection
  ● green
  ● blue
  ● purple
  ● gray
  ○ (none)

  ↑/↓  select   enter  confirm   esc  cancel
```

- Each row shows the actual color pip in that row's color.
- If the session already has a color file, the cursor starts on that row.
  Otherwise it starts on `(none)`.
- Enter writes the file (or deletes it for `(none)`) and exits 0.
- Esc or `q` exits 0 without writing.

## Storage

Path: `~/.claude/tend-color/<session-id>`
Contents: lowercase color name + trailing newline (`red\n`).
Encoding: UTF-8, single line.

### Atomic writes

Both `tend` (reading every ~2s) and `tend-color` (writing on user confirm)
touch the same file. Writes must be atomic so tend never sees an empty or
partial file: write to `<session-id>.tmp` in the same directory, then
`rename(2)` it over the final name. POSIX `rename` is atomic within a
filesystem, which `~/.claude/tend-color/` always is.

Deletes use plain `unlink` (atomic by itself).

### Garbage collection

When tend enumerates sessions, it computes the set of current session IDs.
For any file in `~/.claude/tend-color/` whose name isn't in that set, the
file is unlinked. Guarded by "only GC when enumeration produced ≥ 1
session" to avoid wiping color files on transient FS errors.

tend-color does **not** GC on its own — it only writes/deletes its target
file. tend is the natural place because it already walks the session
universe.

## Color palette

Seven named colors plus `(none)`. RGB values harmonize with tend's existing
One Dark-ish state palette so the pips don't clash with the rest of the
chrome:

| name   | RGB           | notes                              |
| ------ | ------------- | ---------------------------------- |
| red    | E0 6C 75      | matches tend's `State::Error`      |
| orange | E5 96 4B      | warm amber, slightly redder        |
| yellow | E5 C0 7B      | matches tend's `State::NeedsYou`   |
| green  | 98 C3 79      | matches tend's `State::Done`       |
| blue   | 61 AF EF      | One Dark blue                      |
| purple | C6 78 DD      | One Dark purple                    |
| gray   | 5C 63 70      | matches tend's `State::Stale`      |

The name → RGB mapping is duplicated in tend-color (for the picker) and in
tend (for rendering). Acceptable duplication: 7 entries, won't change.

## tend patch (separate, upstream PR)

The local tend changes are scoped to:

1. **`model.rs`** — add `pub tint: Option<Tint>` to `Session`, plus a
   `Tint` enum with the 7 variants and `color() -> ratatui::style::Color`.
2. **`discovery.rs`** — in `load_sessions`, after building each session,
   read `~/.claude/tend-color/<session-id>` and parse into `Tint`.
   At end of function, call `gc(current_ids)`.
3. **`ui.rs`** — in `compact_item` and `session_item` insert a pip span
   (colored `● ` when `tint` is `Some`, two spaces when `None`) before
   the session name. Update the `w` / `left_w` width accounting in both.
4. **`README.md`** — document the file convention under Extensions.

The patch is opt-in by absence: if `~/.claude/tend-color/` doesn't exist
or is empty, nothing changes visually.

## Testing

- **`color`**: `FromStr`/`Display` round-trip; unknown names parse to `None`.
- **`store`**:
  - `read` for missing file → `None`
  - `write` then `read` round-trips through atomic rename
  - `write` then `clear` removes the file
  - `gc(current_ids)` removes only files not in the set
- **TUI**: no automated test. Visual verification by the user.

## Non-goals

- **Not a state machine.** The pip has no semantics beyond "I, the user,
  tagged this with this color." tend's existing State enum continues to
  drive lifecycle color.
- **No cross-session sync, no per-project default, no cwd/branch fallback.**
  Session-ID-tied means session-ID-tied. Color a new Claude session and
  this one stays its color.
- **No live preview from tend-color back into tend.** tend is suspended
  while the extension runs; you only see the new pip on return.

## Repository layout

```
tend-color/
├── Cargo.toml          two bins, one lib
├── README.md
├── DESIGN.md           this file
├── src/
│   ├── lib.rs          re-exports + `run()`
│   ├── color.rs        Color enum + RGB table
│   ├── store.rs        read/write/clear/gc with atomic rename
│   ├── tui.rs          crossterm picker
│   └── bin/
│       ├── tend-color.rs        thin wrapper → run()
│       └── tend-action-color.rs thin wrapper → run()
└── tests/
    └── store.rs        round-trip + GC integration tests
```
