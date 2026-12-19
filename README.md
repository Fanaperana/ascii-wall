# ascii-wall

A live ASCII-art wallpaper for Windows 11, built on [Rune](https://github.com/anomalyco/rune).
It sits behind your desktop icons, turns a photo, GIF or video into colored characters,
and reacts to your mouse: characters bend away from the cursor and a click sends a ripple.

![gold.js mod: plasma in gold ink with sparkles and a cursor dent](docs/gold.png)

## Run

```powershell
cargo run --release -p ascii-wall -- plasma
cargo run --release -p ascii-wall -- C:\path\to\photo.jpg --style snow --particles snow
cargo run --release -p ascii-wall -- orbits
```

The tray icon lets you pick a mod, an effect or a file, pause, and quit.

Styles: `classic`, `snow`, `gold`, `river`, `sea`. Particles: `snow`, `sparkle`, `dust`.

## Mods (Lua or JavaScript)

A mod is one `.lua` or `.js` file in `%APPDATA%\ascii-wall\mods`. Save it and the wallpaper
reloads it within a second. Both languages get the same API:

```lua
function setup(e) return { source = "flow", style = "gold", particles = "sparkle" } end
function frame(e) wall.circle(e.cols / 2, e.rows / 2, 8, { color = "#ffd27a", fill = false }) end
function click(e) wall.burst(e.x, e.y, 30) end
```

```js
const wall = require("./wall");
module.exports = {
  setup: () => ({ source: "flow", style: "gold", particles: "sparkle" }),
  frame: (e) => wall.circle(e.cols / 2, e.rows / 2, 8, { color: "#ffd27a", fill: false }),
  click: (e) => wall.burst(e.x, e.y, 30),
};
```

See [mods/README.md](mods/README.md) for every hook and drawing call.

![orbits example mod](docs/orbits.png)

Mods run in a sandbox: no files, no network, and a time limit for each call.

## Light on your PC

The wallpaper runs in Windows efficiency mode at idle priority. It stops drawing when a
window covers the desktop, and it lowers its frame rate when the system is busy.
Measured at 2560x1600: about 2% of a 16-thread CPU while it animates.
