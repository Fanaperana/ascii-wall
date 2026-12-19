// The wall API for JavaScript mods: `const wall = require("./wall");`. Every call adds a
// draw command; the host reads them after each hook. Coordinates are cells (x = column,
// y = row); levels are 0..1.
let cmds = [];
const add = (c) => { cmds.push(c); };
const opt = (o) => o || {};
const lvl = (o) => (o.level === undefined ? 1 : o.level);
const col = (o) => (o.color === undefined ? null : o.color);

function hash(x, y, z) {
  const n = Math.sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453;
  return (n - Math.floor(n)) * 2 - 1;
}
const sm = (t) => t * t * (3 - 2 * t);
const lerp = (a, b, t) => a + (b - a) * t;

module.exports = {
  circle(x, y, r, o) { o = opt(o); add(["circle", x, y, r, lvl(o), col(o), o.fill !== false]); },
  line(x0, y0, x1, y1, o) { o = opt(o); add(["line", x0, y0, x1, y1, lvl(o), col(o)]); },
  rect(x, y, w, h, o) { o = opt(o); add(["rect", x, y, w, h, lvl(o), col(o), o.fill !== false]); },
  text(x, y, s, o) { o = opt(o); add(["text", x, y, String(s), col(o)]); },
  // Fills column x + i from row tops[i] to row bottoms[i] for each i: one call for a
  // whole terrain band, skyline or water area.
  columns(x, tops, bottoms, o) { o = opt(o); add(["columns", x, tops, bottoms, lvl(o), col(o)]); },
  push(x, y, r, strength) { add(["push", x, y, r, strength === undefined ? 1 : strength]); },
  ripple(x, y) { add(["ripple", x, y]); },
  burst(x, y, n) { add(["burst", x, y, n === undefined ? 24 : n]); },
  // Calls f(u, v) on a cols x rows grid (u, v in 0..1), stretched over the wallpaper.
  shade(cols, rows, f, o) {
    o = opt(o);
    const bytes = new Uint8Array(cols * rows);
    let i = 0;
    for (let row = 0; row < rows; row++) {
      const v = rows > 1 ? row / (rows - 1) : 0;
      for (let c = 0; c < cols; c++) {
        const u = cols > 1 ? c / (cols - 1) : 0;
        const l = Math.min(1, Math.max(0, f(u, v) || 0));
        bytes[i++] = Math.round(l * 255);
      }
    }
    add(["shade", cols, rows, bytes, col(o)]);
  },
  // Smooth value noise in about -1..1.
  noise(x, y, z) {
    z = z || 0;
    const xi = Math.floor(x), yi = Math.floor(y), zi = Math.floor(z);
    const xf = sm(x - xi), yf = sm(y - yi), zf = sm(z - zi);
    const c = (dx, dy, dz) => hash(xi + dx, yi + dy, zi + dz);
    return lerp(
      lerp(lerp(c(0, 0, 0), c(1, 0, 0), xf), lerp(c(0, 1, 0), c(1, 1, 0), xf), yf),
      lerp(lerp(c(0, 0, 1), c(1, 0, 1), xf), lerp(c(0, 1, 1), c(1, 1, 1), xf), yf), zf);
  },
  __take() { const out = cmds; cmds = []; return out; },
};
