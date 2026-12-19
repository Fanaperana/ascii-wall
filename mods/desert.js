// Desert: dunes under the Milky Way, drawn entirely in code. Each dune has a lit face and
// a shadow face; sand streams off the crests in the wind. Move the mouse to shift your
// point of view; the wind blows toward the pointer. Click the sky for a shooting star.
//
// The Milky Way is one wall.shade field. Each dune is a crest line plus two
// wall.columns calls (lit face and shadow face).
const wall = require("./wall");

const PAD = 24; // extra columns on each side, for parallax
const GC = 120, GR = 40; // Milky Way grid
const RAMP = " .:-=+*#%@";
let W = 0, H = 0;
let dunes = [], stars = [], milky = [], grains = [], shooting = [];
let view = 0, wind = 0;

function hash(n) {
  const s = Math.sin(n * 12.9898 + 78.233) * 43758.5453;
  return s - Math.floor(s);
}
const rgb = (c, k) => [Math.floor(c[0] * k), Math.floor(c[1] * k), Math.floor(c[2] * k)];

// A dune line: long smooth swells, sharp crests (abs of a sine), no noise jitter.
function duneLine(x, base, amp, freq, seed) {
  // Sawtooth: a gentle wind side rises over 70% of each wave, a steep lee side falls.
  const p = x * freq / (2 * Math.PI) + seed;
  const f = p - Math.floor(p);
  const saw = f < 0.7 ? Math.pow(f / 0.7, 1.4) : Math.pow(1 - (f - 0.7) / 0.3, 0.8);
  const swell = Math.sin(x * freq * 0.31 + seed * 2.1) * 0.5 + 0.5;
  return base - amp * (0.6 * saw * (0.6 + 0.4 * swell) + 0.4 * swell);
}

// Dune layers, far to near: base row, height, wave length, parallax depth, colors.
const LAYERS = [
  { base: 0.7, amp: 0.13, freq: 0.07, depth: 3, lit: [150, 120, 110], dark: [44, 36, 46] },
  { base: 0.84, amp: 0.18, freq: 0.055, depth: 8, lit: [200, 160, 125], dark: [56, 44, 50] },
  { base: 1.0, amp: 0.22, freq: 0.042, depth: 16, lit: [236, 196, 150], dark: [70, 54, 56] },
];

function setup(e) {
  W = e.cols;
  H = e.rows;
  dunes = LAYERS.map((L, k) => {
    const line = [];
    for (let c = -PAD; c <= W + PAD; c++) line[c + PAD] = duneLine(c, H * L.base, H * L.amp, L.freq, 1.7 + k * 2.3);
    return line;
  });
  stars = [];
  const n = Math.floor(W * H * 0.014);
  for (let s = 1; s <= n; s++) {
    stars.push({ x: Math.floor(hash(s * 3.1) * W), y: Math.floor(Math.pow(hash(s * 7.7), 1.2) * H * 0.7), p: hash(s * 1.3) });
  }
  // The Milky Way: a diagonal band from low left to high right, with dark dust lanes.
  milky = [];
  for (let r = 0; r < GR; r++) {
    for (let g = 0; g < GC; g++) {
      const u = g / (GC - 1), v = r / (GR - 1);
      const across = (v - (0.78 - 0.75 * u) + 0.05 * wall.noise(u * 3, 1, 4)) / 0.06;
      const band = Math.exp(-across * across);
      const glow = 0.5 + 0.5 * wall.noise(u * 12, v * 8, 3);
      const lane = Math.abs(across) < 0.5 ? 0.45 * Math.max(0, wall.noise(u * 6, 2, 8) + 0.3) : 0;
      milky.push(Math.max(0, band * glow * 1.25 - lane - 0.12));
    }
  }
  grains = [];
  return {
    source: "none",
    style: { ramp: RAMP, threshold: 0, gamma: 1, shimmer: 0.2, tint: "vivid" },
    reactions: false, // the pointer and clicks have their own effects below
    fps: 24,
  };
}

function frame(e) {
  const t = e.t, dt = e.dt;
  const target = e.mouse ? (e.mouse.x / W - 0.5) * 2 : 0;
  view += (target - view) * Math.min(1, dt * 2.5);
  // Wind: a steady breeze, stronger toward the side the pointer is on.
  wind = 4 + 10 * view;

  // Land top per column, so the sky stops at the first dune.
  const shift = LAYERS.map((L) => Math.round(view * L.depth));
  const lineAt = (k, c) => dunes[k][Math.max(0, Math.min(W + 2 * PAD, c + shift[k] + PAD))];
  const top = [];
  for (let c = 0; c < W; c++) top[c] = Math.floor(Math.min(lineAt(0, c), lineAt(1, c), lineAt(2, c)));

  // Sky: the Milky Way field (none below the land), then stars.
  let i = -1;
  wall.shade(GC, GR, (u, v) => {
    i++;
    const c = Math.min(W - 1, Math.floor(u * (W - 1)));
    return v * (H - 1) < top[c] - 1 ? milky[i] : 0;
  }, { color: [196, 182, 236] });
  for (const s of stars) {
    if (s.y >= top[s.x] - 1) continue;
    const b = hash(s.p * 1000 + Math.floor(t * (0.6 + s.p) + s.p * 9));
    const ch = b > 0.95 ? "*" : b > 0.75 ? "+" : ".";
    wall.text(s.x, s.y, ch, { color: rgb([214, 222, 255], 0.35 + 0.65 * b) });
  }

  // Dunes, far to near: each draws only down to the dune in front of it. The face that
  // looks left (toward the low moon) is lit; the other is in shadow.
  for (let k = 0; k < LAYERS.length; k++) {
    const L = LAYERS[k];
    const crest = [], crestB = [], litT = [], litB = [], darkT = [], darkB = [];
    for (let c = 0; c < W; c++) {
      const y = Math.floor(lineAt(k, c));
      let front = H;
      for (let j = k + 1; j < LAYERS.length; j++) front = Math.min(front, Math.floor(lineAt(j, c)));
      const visible = y < front;
      crest[c] = visible ? y : 1;
      crestB[c] = visible ? y : 0;
      const slope = lineAt(k, c + 1) - lineAt(k, c - 1);
      const lit = slope > 0;
      const bottom = front - 1;
      litT[c] = visible && lit ? y + 1 : 1;
      // Light falls on the sand just below a lit crest, then the dune fades into the dark.
      litB[c] = visible && lit ? Math.min(bottom, y + 5) : 0;
      darkT[c] = visible && !lit ? y + 1 : 1;
      darkB[c] = visible && !lit ? bottom : 0;
    }
    wall.columns(0, crest, crestB, { level: 0.5, color: rgb(L.lit, 1.05) });
    wall.columns(0, litT, litB, { level: 0.16, color: L.lit });
    wall.columns(0, darkT, darkB, { level: 0.03, color: L.dark });
  }

  // Sand streams off the nearest crests in the wind.
  if (grains.length < 160 && Math.random() < 0.9) {
    for (let n = 0; n < 3; n++) {
      const c = Math.floor(Math.random() * W);
      const k = 1 + Math.floor(Math.random() * 2);
      const y = lineAt(k, c);
      if (Math.floor(y) === top[c] || k === 2) grains.push({ x: c, y: y - 0.5, vx: wind * (0.6 + Math.random()), vy: -0.6 - Math.random(), life: 1 + Math.random() });
    }
  }
  for (let g = grains.length - 1; g >= 0; g--) {
    const p = grains[g];
    p.x += p.vx * dt;
    p.y += p.vy * dt;
    p.vy += 1.4 * dt;
    p.life -= dt;
    if (p.life <= 0 || p.x < 0 || p.x >= W) { grains.splice(g, 1); continue; }
    wall.text(p.x, p.y, p.life > 0.5 ? "," : ".", { color: rgb([236, 206, 160], 0.4 + 0.5 * Math.min(1, p.life)) });
  }

  // Shooting stars: a streak with a fading tail.
  for (let s = shooting.length - 1; s >= 0; s--) {
    const o = shooting[s];
    const a = (t - o.t0) / 1.1;
    if (a > 1) { shooting.splice(s, 1); continue; }
    for (let k = 0; k < 14; k++) {
      const d = a * 50 - k;
      const x = o.x + d * o.dx, y = o.y + d * 0.35;
      const c = Math.floor(x);
      if (c >= 0 && c < W && y < top[c] - 1) {
        wall.text(x, y, k === 0 ? "*" : k < 5 ? "-" : ".", { color: rgb([240, 236, 255], (1 - k / 14) * (1 - a * 0.6)) });
      }
    }
  }
}

function click(e) {
  shooting.push({ x: e.x, y: Math.min(e.y, H * 0.45), t0: e.t, dx: e.x < W / 2 ? 1 : -1 });
}

module.exports = { setup, frame, click };
