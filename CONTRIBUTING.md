# Contributing to ascii-wall

Thank you for your interest. There are three easy ways to help:

1. **Share a mod.** Open an issue with the *Mod showcase* template, or send a pull request
   that adds your mod to [`mods/`](mods/).
2. **Report a bug** with the *Bug report* template. A `--render` PNG or GIF helps a lot.
3. **Improve the code.** Read the rules below first.

## Set up

You need Windows 10 or 11, the stable Rust toolchain, and the MSVC build tools (for the
vendored Lua). The first build compiles Rune and takes about 15 minutes.

```powershell
cargo test --workspace
cargo run --release -p ascii-wall -- nightcity
cargo run --release -p ascii-wall -- moonpeak --render out.gif --size 1280x720 --seconds 6 --click 640,250
```

Use `--render` to check a visual change. A screenshot tool cannot see the desktop layer.

## Architecture

| Crate | What it does |
|---|---|
| `ascii-core` | All the logic, with no UI and no OS calls: image to glyph grid, effects, ink styles, particles, the draw-command overlay, frame pacing. |
| `ascii-script` | The mod hosts: Lua 5.4 (mlua) and JavaScript (Rune's PsychoScript) with one shared `wall` API. |
| `ascii-wall` | The Windows app: puts a Rune window behind the desktop icons, reads the mouse, runs the render thread and the tray. |

Dependencies point one way: `ascii-wall` → `ascii-script` → `ascii-core`.

## Rules for a pull request

- One behavior for each pull request, with a test for it. A bug fix comes with a test
  that fails before the fix.
- Run these before you push:
  ```powershell
  cargo fmt --all
  cargo clippy --workspace --all-targets
  cargo test --workspace
  ```
- Keep it light. The wallpaper must stay below about 5% CPU while it animates, and near 0
  when nothing moves. Measure with `--windowed` and say what you measured.
- Mods are untrusted code. Never give a script access to files, the network or processes.
- Every mod in `mods/` must pass the `every_bundled_mod_loads_and_runs_cleanly` test.

## Adding a mod to `mods/`

- One file, `.lua` or `.js`, with a comment at the top that says what it shows and what
  the mouse and a click do.
- Only original work, or work you have the right to share under the MIT license.
- Add it to `BUNDLED` in `crates/ascii-wall/src/mods.rs`, and raise the mod count in the
  bundled-mods test.
