<h1 align="center">ascii-wall</h1>

<p align="center">
  <b>A live ASCII-art wallpaper for Windows that reacts to your mouse.<br>
  Photos, GIFs and videos become moving characters. Lua and JavaScript mods make it yours.</b>
</p>

<p align="center">
  <a href="https://github.com/Fanaperana/ascii-wall/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Fanaperana/ascii-wall/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white">
  <img alt="Rust 2024" src="https://img.shields.io/badge/rust-2024-B7410E?logo=rust&logoColor=white">
  <a href="https://github.com/anomalyco/rune"><img alt="Built with Rune" src="https://img.shields.io/badge/built%20with-Rune-7c3aed"></a>
  <a href="mods/README.md"><img alt="Mods in Lua or JavaScript" src="https://img.shields.io/badge/mods-Lua%20%7C%20JavaScript-2C2D72?logo=lua&logoColor=white"></a>
  <img alt="About 2% CPU" src="https://img.shields.io/badge/CPU-~2%25%20while%20animating-2ea44f">
  <a href="CONTRIBUTING.md"><img alt="PRs welcome" src="https://img.shields.io/badge/PRs-welcome-ff69b4.svg"></a>
</p>

<p align="center">
  <img src="docs/hands.gif" alt="Two marble hands reaching for each other, drawn in Dot Cross: dots for tone, crosses on the edges, gold where the bones show. A Perlin noise field flows down over the screen, and the characters bend away from the mouse." width="100%">
  <br><sub>A photo in the <b>Dot Cross</b> look: a Perlin noise field flows over it, and the characters bend away from the mouse.</sub>
</p>

<p align="center">
  <img src="docs/nightcity.gif" alt="nightcity mod: a city skyline on a lake under the moon. The view shifts with the mouse, and a click launches a firework." width="100%">
  <br><sub><code>nightcity.lua</code>: the view shifts with your mouse, windows go on and off, and a click launches a firework.</sub>
</p>

## Features

- **Lives behind your desktop icons.** Your icons, shortcuts and right-click menu keep working.
- **Any picture, GIF or video.** It becomes colored ASCII, and MP4 plays as moving ASCII.
- **Reacts to you.** Characters bend away from the cursor, and a click sends a ripple.
- **Three render modes:** `ascii` (characters), `blocks` (2x2 sub-pixels per cell) and `braille` (2x4 dots per cell), with `bayer` or `diffuse` dithering for smooth gradients. Blocks and braille show 4 or 8 times the detail of ASCII.
- **Backdrop:** a soft colored block behind each character. Blocks blend smoothly from cell to cell and always stay dimmer than the character on top.
- **Ink styles:** `classic`, `snow`, `gold`, `river` and `sea`. Add particles: `snow`, `sparkle` or `dust`.
- **Six night scenes drawn in code**, with no video file: `nightcity`, `moonpeak`, `aurora`, `moonsea`, `desert` and `underwater`. Each one reacts to the mouse in its own way.
- **Mods in Lua or JavaScript.** One file is one wallpaper. Save the file and the wallpaper reloads in less than a second.
- **Light on your PC.** It stops drawing when a window covers the desktop, and it lowers its frame rate when your apps need the CPU.

## Gallery

<table>
  <tr>
    <td width="50%"><img src="docs/moonpeak.gif" alt="moonpeak mod: snowy peaks under a large moon, mist and falling snow"><br><sub><code>moonpeak.js</code>: snowy peaks, a moon behind the summit, mist, and snow that moves away from the cursor. A click sends a shooting star.</sub></td>
    <td width="50%"><img src="docs/gold.png" alt="gold mod: a plasma effect in gold ink with sparkles"><br><sub><code>gold.js</code>: plasma in gold ink with sparkles. A click throws out a ring of sparks.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/orbits.png" alt="orbits mod: colored rings orbit the screen center"><br><sub><code>orbits.lua</code>: a custom shape. Rings follow the mouse, and a click drops a planet.</sub></td>
    <td width="50%"><img src="docs/aurora.gif" alt="aurora mod: northern lights over snowy peaks, mirrored in a lake"><br><sub><code>aurora.lua</code>: northern lights over snowy peaks, mirrored in a lake. The curtains lean toward the cursor, and a click sends a pulse of light along them.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/moonsea.gif" alt="moonsea mod: a full moon over the sea, with a light path and surf"><br><sub><code>moonsea.lua</code>: a full moon over the sea. The cursor catches moonlight on the water; a click drops a stone or sends a shooting star.</sub></td>
    <td width="50%"><img src="docs/desert.gif" alt="desert mod: dunes under the Milky Way"><br><sub><code>desert.js</code>: dunes under the Milky Way. Sand blows off the crests, the wind follows the cursor, and a click sends a shooting star.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/underwater.gif" alt="underwater mod: light rays, jellyfish, bubbles and kelp"><br><sub><code>underwater.js</code>: light rays, jellyfish that swim away from the cursor, and kelp. Bubbles trail the cursor, and a click releases a burst.</sub></td>
    <td width="50%"></td>
  </tr>
</table>

## Quick start

You need Windows 10 or 11, [Rust](https://rustup.rs) (stable), and the MSVC build tools.
The first build compiles Rune and takes about 15 minutes.

```powershell
git clone https://github.com/Fanaperana/ascii-wall
cd ascii-wall
cargo run --release -p ascii-wall -- nightcity
```

More things to try:

```powershell
cargo run --release -p ascii-wall -- moonpeak
cargo run --release -p ascii-wall -- C:\Pictures\forest.jpg --style snow --particles snow
cargo run --release -p ascii-wall -- C:\Videos\waves.mp4 --style sea
cargo run --release -p ascii-wall -- plasma
```

### Your look: `look.toml`

Pictures, videos and effects follow `%APPDATA%\ascii-wall\look.toml`. Save the file and
the wallpaper updates in less than a second (tray: **Edit look**). The default is a
**Dot Cross** look: dots carry the tone, crosses trace the edges, and a slow **noise field**
drifts over the picture so a still photo moves.

```toml
mode = "dotcross"          # ascii | dotcross | blocks | braille
dither = "floyd-steinberg" # none | bayer | floyd-steinberg
dither_strength = 1.05     # also bg_dither, inverse_dither
brightness = -0.2          # also contrast, vignette
color = "full"             # full (the picture's own colors) | vivid | grayscale | matrix | amber | "#rrggbb"
noise = 0.55               # noise field: noise_direction, noise_scale, noise_speed
mouse = "push"             # push | attract | off: mouse_strength, mouse_radius, mouse_spread
```

The seeded file lists every key with its range. `--set KEY=VALUE` sets any key for one run,
and a mod's `style` table takes the same keys. `--look none` ignores the file.

### Render modes

```powershell
cargo run --release -p ascii-wall -- aurora --render-mode blocks
cargo run --release -p ascii-wall -- C:\Pictures\forest.jpg --render-mode braille --dither diffuse
```

```powershell
cargo run --release -p ascii-wall -- C:\Pictures\forest.jpg --backdrop 0.6
```

`--backdrop` (0 to 1) puts a smooth block behind each character: 0.3 is a faint glow, 1 is
the strongest. A block never outshines its character. The tray has it under **Backdrop**.

`--render-mode` is `ascii`, `dotcross`, `blocks` or `braille`. `--dither` is `none`, `bayer`
(a regular pattern, the default for blocks and braille) or `diffuse` (a grain, Floyd–Steinberg).
In ASCII mode, dither draws with five tones (a space and four glyphs), so the pattern shows. The tray has the same choices under **Render**.

![aurora in ascii, blocks and braille](docs/render-modes.png)

Use the tray icon to choose a mod, an effect or a file, to pause, or to quit.
The next start shows the last source you used.

### Your own video

Any MP4 works. For the best look, use a clip with bright subjects on a dark background,
because dark areas become empty space. Loop-friendly clips of 10–30 seconds work best:

```powershell
cargo run --release -p ascii-wall -- C:\Videos\clip.mp4 --style river --particles sparkle
```

Only use a video that you have the right to use. A stock clip needs a license, and its
free preview has a watermark that also shows in the ASCII.

## Manager app

`apps/manager` is a desktop app (Tauri v2 + React) that drives the running wallpaper:

- A library of your pictures, videos, mods and effects, with ASCII thumbnails.
- Drop files, browser images or image links on the window, or paste them with Ctrl+V.
  Image links are downloaded once, checked, and kept in a cache; a dead link keeps the current wallpaper.
- Every look setting from `look.toml`, in tabs with a filter: sliders you can also type into, a palette
  with a color picker for the ink, a reset per setting and per group, and a live preview.
  Every change applies to the running wallpaper at once, font size included.
- Starts at login, in the tray with the wallpaper (turn it off in the header or the tray menu).
- One copy only: opening it again shows the window that already runs.
- Desktop right-click → **Show more options** → **ASCII Wall manager** opens it.

### Install

```powershell
cd apps/manager; pnpm install; pnpm tauri build
& ".\src-tauri\target\release\bundle\nsis\ASCII Wall_0.1.0_x64-setup.exe"
```

The build compiles the wallpaper too and ships it beside the manager. The installer is per user
(no admin rights); uninstall it from Settings → Apps, which also removes the login and menu entries.

For development: `pnpm tauri dev`. The manager talks to the wallpaper over a local socket
(`crates/ascii-control`) and saves settings to `look.toml`, so a wallpaper started with `--set`
flags ignores the sliders: start it without flags.

## Make your own wallpaper

A mod is one `.lua` or `.js` file in `%APPDATA%\ascii-wall\mods`. Open it from the tray
(**Mods → Open mods folder**). Edit and save it, and the wallpaper reloads in less than a
second. If your mod has an error, the error shows in red on the bottom row, and the last
good version keeps running.

Both languages have the same hooks and the same `wall` API:

```lua
-- ripples.lua: a dark sea of dots, with rings where you click
local rings = {}

function setup(e)
  return { source = "none", style = "sea", particles = "dust" }
end

function frame(e)
  local tops, bottoms = {}, {}
  for c = 0, e.cols - 1 do
    tops[c + 1] = e.rows * 0.6 + math.sin(c * 0.08 + e.t) * 2
    bottoms[c + 1] = e.rows - 1
  end
  wall.columns(0, tops, bottoms, { level = 0.3, color = "#3a6a8a" })
  for _, r in ipairs(rings) do
    wall.circle(r.x, r.y, (e.t - r.t) * 20, { level = 0.8, fill = false })
  end
end

function click(e) rings[#rings + 1] = { x = e.x, y = e.y, t = e.t } end
```

```js
// pulse.js: a glowing ring that follows the mouse
const wall = require("./wall");

module.exports = {
  setup: () => ({ source: "flow", style: "gold", particles: "sparkle" }),
  frame(e) {
    if (!e.mouse) return;
    const r = 6 + Math.sin(e.t * 3) * 2;
    wall.circle(e.mouse.x, e.mouse.y, r, { level: 0.9, color: "#ffd27a", fill: false });
  },
  click: (e) => wall.burst(e.x, e.y, 30),
};
```

| Hook | Called |
|---|---|
| `setup(e)` | at start and after each reload. Return the source, style, particles and fps. |
| `frame(e)` | every frame, with `t`, `dt`, `cols`, `rows` and `mouse`. |
| `move(e)` | when the mouse moves over the desktop. |
| `click(e)` | when you click the desktop. |

Drawing calls: `circle`, `line`, `rect`, `text`, `columns`, `shade`, `push`, `ripple`,
`burst` and `noise`. The [mod guide](mods/README.md) describes each one.

Record a GIF of your mod and share it in a [Mod showcase](https://github.com/Fanaperana/ascii-wall/issues/new?template=mod_showcase.yml) issue:

```powershell
cargo run --release -p ascii-wall -- YOURMOD --render demo.gif --size 1280x720 --seconds 6 --click 640,250
```

Mods run in a sandbox. They cannot read or write files, use the network or start
programs, and each call has a time limit.

## Light on your PC

| Measured at 2560x1600 on a 16-thread CPU (a photo with the noise field, or the `nightcity` mod) | CPU |
|---|---|
| Animating, PC quiet | 0.30–0.32 cores (about 2% of the machine) |
| Animating, half the cores busy with other work | 0.26–0.33 cores |
| Animating, every core busy with other work | 0.11–0.21 cores |
| A window covers the desktop | about 0 (0.003 cores) |
| A still picture with the noise field off, mouse not moving | 0.02 cores |

The frame pacer drops the frame rate to 15 fps as soon as the system gets busy, and it is
back at full rate about 1.5 s after the load ends. The process keeps normal priority:
at idle priority Windows stalled it for seconds under load, which looked like a freeze.

## How it works

```mermaid
flowchart LR
  src["Picture, GIF, MP4<br>or effect"] --> core
  mod["Lua / JS mod"] -- "wall.* commands" --> core
  mouse["Mouse hook"] --> core
  core["ascii-core<br>glyph grid, ink, particles,<br>overlay, pointer physics"] --> raster["Glyph raster<br>(engine thread)"]
  raster --> rune["Rune window<br>behind the icons"]
```

- [`crates/ascii-core`](crates/ascii-core) holds all the logic, with no UI and no OS calls.
- [`crates/ascii-script`](crates/ascii-script) runs mods: Lua 5.4 through mlua, and JavaScript through Rune's PsychoScript.
- [`crates/ascii-wall`](crates/ascii-wall) is the Windows app. It parents a Rune window between the desktop icons and the wallpaper, reads the mouse with a low-level hook, and draws on a background thread.

## Contributing

Mods, bug reports and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md)
and the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, such as a
sandbox escape, see [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The bundled mods use the same license.

## Credits

- [Rune](https://github.com/anomalyco/rune) for the window, the tray, the video decoding and the PsychoScript JavaScript engine.
- [mlua](https://github.com/mlua-rs/mlua) and [Lua](https://www.lua.org) for Lua mods.
- [fontdue](https://github.com/mooman219/fontdue) for glyph rasterization, and [image](https://github.com/image-rs/image) for image decoding.
- Inspired by the ASCII video art that people share on social media.
