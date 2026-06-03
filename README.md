# tend-color

A tiny [tend](https://github.com/jah2488/tend) extension that lets you tag a
session with a colored pip. tend renders the pip (`●`) before the session
name so you can visually flag "important", "blocked", "done", etc. — on top
of tend's existing state-driven coloring.

The pip is **session-ID-tied**: it disappears when you start a new `claude`
session, even in the same directory. Each tagged session is one tiny file
under `~/.claude/tend-color/<session-id>`. tend garbage-collects stale
entries as it enumerates sessions.

## Install

Requires a [Rust toolchain](https://rustup.rs).

```sh
git clone https://github.com/MattRice12/tend-color.git
cd tend-color
cargo install --path .
```

This builds two binaries:

- `tend-color` — the direct CLI: `tend-color <session-id>`
- `tend-action-color` — the same entry point under the name tend's
  extension discovery looks for on `PATH`.

Both land in `~/.cargo/bin`, which should be on your `PATH`.

You also need tend with color-pip rendering. Until that lands upstream, build
the patched fork at `~/programming/tools/tend/` locally.

## Usage

From inside tend:

1. Highlight a session with `↑`/`↓` or `j`/`k`.
2. Press `Enter` (or `a`) to open the action menu.
3. Press `C` (or arrow to "Color" and `Enter`).
4. Use `↑`/`↓` to pick a color, `Enter` to confirm, `Esc` to cancel.

The colored pip appears next to the session name when you return to tend.
Choosing `(none)` clears it.

You can also invoke directly:

```sh
tend-color <session-id>
```

Useful for scripting or non-tend setups.

## File convention

`~/.claude/tend-color/<session-id>` is a plain text file containing one
lowercase color name:

```
red    | orange | yellow | green | blue | purple | gray
```

Anything can write this file — a script, an editor extension, a Slack bot —
and tend will pick it up on its next refresh. Missing file = no pip.

## Colors

A small palette tuned to harmonize with tend's existing One Dark-ish chrome:

- **red** — matches tend's Error accent
- **orange** — warm amber, slightly redder than yellow
- **yellow** — matches tend's Needs-You accent
- **green** — matches tend's Done accent
- **blue** — One Dark blue
- **purple** — One Dark purple
- **gray** — matches tend's Stale accent

See [DESIGN.md](./DESIGN.md) for the full spec.

## License

MIT.
