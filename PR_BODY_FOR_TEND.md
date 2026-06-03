## Summary

Adds a small colored pip (`●`) before a session's name, driven by a tiny
file convention any external tool can write to.

The pip is a *user-chosen* flag — distinct from the existing state-driven
left rule — useful for "mine", "blocked on review", "priority", etc. tend
doesn't pick or persist the color itself; it just reads:

```
~/.claude/tend-color/<session-id>
```

containing a single lowercase color name on one line:

```
red | orange | yellow | green | blue | purple | gray
```

Missing file (or unrecognized contents) → no pip. Both compact rows and
full cards reserve two columns of pip space so tinted and untinted rows
stay aligned. Stale tint files (session id no longer present) are
garbage-collected each enumeration pass, guarded on a non-empty
enumeration so transient FS errors don't wipe colors.

## Why this shape

Framing the change as a *file convention* (not "integrate with tool X")
keeps tend's surface area minimal and its read-only promise intact:

- No new dependency. No new config. No new command-line flags.
- tend never writes the file — the producer side is whatever the user
  installs (the first writer is the separate
  [`tend-color`](https://github.com/MattRice12/tend-color) extension, but
  a one-line shell script works just as well).
- Opt-in by absence: if `~/.claude/tend-color/` doesn't exist, the patch
  is a no-op.

## What changed

- New module `src/tint.rs` with the 7-variant `Tint` enum, `parse`,
  `read_for(session_id)`, `gc(current_ids)`, and unit tests.
- `Session` gains a `tint: Option<Tint>` field.
- `discovery::load_sessions` reads the tint for each enumerated session
  and calls `tint::gc` at the end of the pass.
- `ui::compact_item` and `ui::session_item` render `● ` in the tint
  color before the session name, or two blank spaces when unset. Width
  accounting (`w` / `left_w`) is updated in both.
- README gains a `## Session tints` section under Extensions.

## Test plan

- [x] `cargo test` — 19 tests pass (4 new for `tint`).
- [x] `cargo clippy --all-targets -- -D warnings` — clean.
- [x] `cargo build --release` — clean.
- [x] `tend --list-actions` discovers the companion `tend-action-color`
  extension when installed.
- [x] Manually set `~/.claude/tend-color/<id>` → pip renders.
- [x] Delete the file → pip disappears on next refresh (2s).
- [x] Pip column space preserved when no tint set; row layout unchanged
  for untinted sessions vs. previous behavior.
- [x] GC removes stale entries on next enumeration; orphan `<id>.tmp`
  tempfiles are also swept (in case a writer crashes mid-rename).
