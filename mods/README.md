# ascii-wall mods

A mod is one `.lua` or `.js` file in this folder. Pick it from the tray menu (Mods), or run
`ascii-wall NAME`. Save the file and the wallpaper reloads it within a second. If the new
version has an error, the error shows in red on the bottom row and the last good version
keeps running.

## Hooks

All hooks are optional.

| Hook | Called | Argument |
|---|---|---|
| `setup(e)` | once, and after each reload | `{cols, rows}`; return the config below |
| `frame(e)` | every frame | `{t, dt, cols, rows, mouse}`; `mouse` is `{x, y}` or nil |
| `move(e)` | when the mouse moves over the desktop | `{x, y, t}` |
| `click(e)` | on a click on the desktop | `{x, y, t}` |

Coordinates are character cells: `x` is the column, `y` is the row. Cells are about twice
as tall as wide; `circle` corrects for that.

## Config (return value of `setup`)

- `source`: `"plasma"`, `"rain"`, `"flow"`, `"none"`, or an image, GIF or video file name
  relative to the mod file.
- `style`: `"classic"`, `"snow"`, `"gold"`, `"river"`, `"sea"`, or a table with `preset`,
  `ramp` (dark to light characters), `threshold` (0..1: darker is empty), `gamma`,
  `shimmer` (0..1), `tint` (`"source"`, `"vivid"`, `{muted = 0.5}` or `{dark, light}`),
  `backdrop` (0..1: a smooth block behind each lit cell, always dimmer than its glyph),
  `mode` (`"ascii"`, `"blocks"`, `"braille"`) and `dither` (`"none"`, `"bayer"`, `"diffuse"`;
  blocks and braille default to `"bayer"`). In blocks and braille, shapes and `wall.shade`
  draw at sub-pixel resolution; `wall.text` stays characters. `--render-mode` and the tray win
  over the mod's choice. `mode = "dotcross"` and every other `look.toml` key also work here:
  `dither_strength`, `bg_dither`, `inverse_dither`, `brightness`, `contrast`, `vignette`,
  `color`, `noise`, `noise_direction`, `noise_scale`, `noise_speed`, `glow`, `mouse`,
  `mouse_strength`, `mouse_radius`, `mouse_spread`.
- `particles`: `"snow"`, `"sparkle"`, `"dust"`, or a table with `kind`, `count`, `color`,
  `glyphs`, `speed`.
- `reactions`: `false` turns off the built-in mouse bend and click ripple.
- `fps`: frame rate for this mod (the wallpaper still slows down when the PC is busy).

## Drawing (`wall.*`)

Colors are `"#rrggbb"` or `{r, g, b}`. Levels are 0..1 (how bright and dense a character is).

- `wall.circle(x, y, r, {level, color, fill})`
- `wall.line(x0, y0, x1, y1, {level, color})`
- `wall.rect(x, y, w, h, {level, color, fill})`
- `wall.text(x, y, "text", {color})`
- `wall.columns(x, tops, bottoms, {level, color})`: fills column `x + i` from row
  `tops[i]` to row `bottoms[i]`. One call draws a whole mountain range, skyline or lake,
  so use it for terrain instead of one line per column.
- `wall.shade(cols, rows, function(u, v) return level end, {color})`: a coarse grid
  stretched over the screen. Keep it small (for example 96 x 32).
- `wall.push(x, y, radius, strength)`: bends characters; a negative strength pulls.
- `wall.ripple(x, y)`, `wall.burst(x, y, n)`
- `wall.noise(x, y, z)`: smooth noise in -1..1.

In JavaScript, get the API with `const wall = require("./wall");` and export the hooks
with `module.exports = { setup, frame, move, click }`.

## Layers: the brighter mark wins

Shapes do not cover each other in drawing order: in each cell the mark with the higher
level wins. Text always wins. To put a dark hill in front of a bright moon, draw only the
visible part of each layer, as `nightcity.lua` and `moonpeak.js` do: they keep the top
row of the land for each column and draw the moon only above it.

## Make a GIF of your mod

```powershell
ascii-wall YOURMOD --render demo.gif --size 1280x720 --seconds 6 --click 640,250
```

The pointer sweeps across the screen and clicks once halfway.

## Limits

Mods cannot read or write files, use the network, or start programs. A hook that runs too
long is stopped and its error is shown.
