# ascii-wall

Live ASCII wallpaper for Windows, built on Rune (github.com/anomalyco/rune, pinned rev in Cargo.toml).

## Commands
- `cargo test --workspace` — core and loader tests (fast; no window).
- `cargo run --release -p ascii-wall -- plasma` — run as the wallpaper. First build of Rune takes ~14 min.
- `cargo run --release -p ascii-wall -- <source> --render out.png --size 2560x1600 --seconds 1 --click 640,360`
  — headless render to PNG; use it to check visual changes (screenshot tools cannot see the desktop layer).
  A `.gif` path records an animated demo (pointer sweep plus one click) for the README.
- `cargo clippy --workspace --all-targets` and `cargo fmt --all` before a commit.
- Manager (`apps/manager`, its own cargo workspace, pnpm only): `pnpm tauri dev`, `pnpm exec tsc -b`,
  `pnpm test`, `pnpm lint`; in `src-tauri`: `cargo test`, `cargo clippy --all-targets -- -D warnings`.

## Architecture
- `crates/ascii-core`: all logic, no UI and no OS calls. Image→grid (`convert`), effects, pointer physics
  (`field`), composition (`scene`), glyph raster (`raster`).
- `crates/ascii-core`: render modes (`render`): `Glyph.ch` is a u16 code, 0x00..0x7f ASCII,
  `BLOCK_BASE + mask` (2x2) and `BRAILLE_BASE + mask` (2x4, bit = row * cols + col). Block and
  braille glyphs are drawn by `render::coverage`, not taken from the font. In those modes the scene
  source and the overlay shapes run at sub-pixel resolution; text marks stay per cell.
- `crates/ascii-core`: `backdrop` fills `Glyph.bg`: blur of the glyph colors, capped at
  `BLOCK_CAP` of the cell's own glyph, then eased so neighbors differ by at most `MAX_STEP`.
- `crates/ascii-core`: `knobs::set` is the one entry point for look settings by name; `look.toml`
  (`ascii-wall/src/lookfile.rs`), `--set` and mod styles all go through it. `tone::Toner` is the
  tone pipeline for every mode (grade → tone curve → bg dither floor → noise field → inverse) and the
  Dot Cross edge map; `noise` is a Perlin field that flows one way and adds to the tone (so it shows on black too).
- `crates/ascii-core`: also ink styles (`style`), particles, frame pacing (`pacing`), and the draw-command
  overlay (`draw`) that mods write into.
- `crates/ascii-script`: mod hosts. Lua 5.4 (mlua, vendored) and JavaScript (Rune's PsychoScript) share one
  `wall` API (`prelude.lua`, `prelude.js`) that returns plain command lists; `decode` turns them into `Cmd`s.
- `mods/`: bundled mods, compiled into the binary and copied to `%APPDATA%\ascii-wall\mods` when missing.
- `crates/ascii-wall`: Windows binary. `engine` thread steps the scene and draws into a `rune::Pixels`;
  Rune only presents it. `desktop` reparents the window behind the icons; `hook` reads the mouse globally.
- `crates/ascii-control`: the control socket (JSON lines, `Request`/`Reply`, `VERSION`) and `look.toml`
  editing (`set_value` keeps comments). The wallpaper serves it from `control.rs`; any client uses `link::request`.
- `apps/manager`: Tauri app; Rust side (`src-tauri`) owns the library, URL fetch and cache, thumbnails
  (headless `--render` of the wallpaper exe) and look writes; the React side renders state and calls commands.
- Dependencies point one way: ascii-wall → ascii-script → ascii-core → (fontdue, thiserror).

## Invariants
- Desktop layering on 24H2+: Progman children in z-order are SHELLDLL_DefView, our window, WorkerW.
  Pre-24H2: our window is a child of the top-level WorkerW. Check with EnumChildWindows if it breaks.
- A still scene must not redraw while the pointer field rests (`Scene::step` returns false): idle CPU ≈ 0.
- Raster is single-threaded on purpose: thread pools raised total CPU (measured 0.86 vs 0.57 cores).
- `dirty::Raster` must give the same bytes as a full `draw_into` (tests check it frame by frame, through a
  double buffer). It tracks each reused buffer by its address, so draw only into buffers that Rune handed
  back or that the raster filled; above `FULL_SHARE` dirty cells it draws in full.
- Mods are untrusted: no io/os/package/load in Lua, no fs in JS, a time limit per hook, bad commands are
  skipped and reported, never a panic. A broken reload keeps the last good mod running.
- Low impact comes from the `Pacer` (drops to 15 fps at once when system CPU is high, recovers
  in ~1.5 s), not from priority: keep normal priority and no EcoQoS. Measured: idle/below-normal
  priority stalled frames 2.5–6.8 s under load; EcoQoS doubled frame work (7 → 13 ms).
- A backdrop block is never brighter than its own glyph and never jumps more than `MAX_STEP` from a
  neighbor (user rule: blocks always blend, never outshine). Empty cells, text and particles get none.
- `look.toml` applies to pictures, videos and effects, never to mods (they keep their own style);
  `--style`/`--natural`/`--classic` skip it. Flags (`Look`) win over everything.
- The render mode is fixed per scene (`set_ink` keeps it); a mode change rebuilds the scene.
- The manager changes the look only through `look.toml` plus `ReloadLook`; it never passes `--set`.
  Every manager knob must be a key `knobs::set` takes (test `every_knob_is_a_key_the_core_takes...`).
- Manager packaging: `pnpm tauri build` stages the wallpaper exe as an `externalBin`
  (`scripts/stage-wall.mjs`), so it lands beside the manager; `src-tauri/windows/hooks.nsh` adds and
  removes the desktop menu entry. Debug builds never write the login (Run key) entry.
- Every bundled mod must pass `every_bundled_mod_loads_and_runs_cleanly`.
