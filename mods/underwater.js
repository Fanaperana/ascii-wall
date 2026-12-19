// Underwater: light rays from the surface, glowing jellyfish, rising bubbles and kelp,
// drawn entirely in code. Jellyfish drift away from the pointer, and bubbles trail from
// it. Click to release a burst of bubbles.
//
// The light rays are one wall.shade field; the creatures are row strings and
// short text runs.
const wall = require("./wall");

const GC = 64, GR = 24; // ray grid
const RAMP = " .:-=+*#%@";
let W = 0, H = 0, BED = 0;
let rays = [], bubbles = [], jellies = [], kelp = [], bed = [], caustic = [];

function hash(n) {
  const s = Math.sin(n * 12.9898 + 78.233) * 43758.5453;
  return s - Math.floor(s);
}
const rgb = (c, k) => [Math.floor(c[0] * k), Math.floor(c[1] * k), Math.floor(c[2] * k)];

// A layer collects characters by row and sends each row as one wall.text call.
function layer() {
  const rows = new Map();
  return {
    put(x, y, ch) {
      x = Math.floor(x); y = Math.floor(y);
      if (x < 0 || x >= W || y < 0 || y >= H) return;
      let r = rows.get(y);
      if (!r) { r = new Array(W).fill(" "); rows.set(y, r); }
      r[x] = ch;
    },
    flush(color) { for (const [y, r] of rows) wall.text(0, y, r.join(""), { color }); },
  };
}

const JELLY_COLORS = [[255, 130, 220], [180, 150, 255], [255, 180, 200], [140, 220, 255]];

function setup(e) {
  W = e.cols;
  H = e.rows;
  BED = Math.floor(H * 0.88);
  rays = [];
  for (let i = 0; i < 7; i++) rays.push({ x: hash(i * 3.7) * 1.2 - 0.1, w: 0.025 + hash(i * 5.1) * 0.04, rate: 0.3 + hash(i * 7.3) * 0.5, ph: hash(i * 9.1) * 6.28 });
  bed = [];
  for (let c = 0; c < W; c++) bed[c] = BED + Math.floor(1.5 + 1.5 * Math.sin(c * 0.07) + wall.noise(c * 0.15, 2, 0) * 1.5);
  kelp = [];
  for (let c = 2; c < W - 2; c += 7 + Math.floor(hash(c) * 12)) kelp.push({ x: c, h: Math.floor(H * (0.15 + 0.3 * hash(c * 1.9))), ph: hash(c * 2.3) * 6.28 });
  jellies = [];
  for (let j = 0; j < 4; j++) {
    jellies.push({ x: W * (0.15 + 0.23 * j), y: H * (0.25 + 0.5 * hash(j * 4.4)), vx: 0, vy: 0, ph: hash(j * 6.6) * 6.28, size: 3 + Math.floor(hash(j * 8.8) * 3), c: JELLY_COLORS[j] });
  }
  bubbles = [];
  for (let b = 0; b < 40; b++) bubbles.push(newBubble(hash(b * 1.1) * W, BED - hash(b * 2.2) * BED));
  caustic = [];
  for (let r = 0; r < 4; r++) {
    let s = "";
    for (let c = 0; c < W + 64; c++) {
      const v = Math.sin(c * 0.21 + r * 1.3) * Math.sin(c * 0.067 - r) + hash(c * 7 + r) * 0.4;
      s += v > 0.75 ? "~" : v > 0.55 ? "-" : " ";
    }
    caustic.push(s);
  }
  return {
    source: "none",
    style: { ramp: RAMP, threshold: 0, gamma: 1, shimmer: 0.25, tint: "vivid" },
    reactions: false, // the pointer and clicks have their own effects below
    fps: 24,
  };
}

function newBubble(x, y) {
  return { x, y, speed: 3 + Math.random() * 6, ph: Math.random() * 6.28, big: Math.random() < 0.25 };
}

function frame(e) {
  const t = e.t, dt = e.dt;

  // Light rays slant down from the surface, sway, and fade with depth.
  const sway = rays.map((r) => r.x + 0.03 * Math.sin(t * r.rate + r.ph));
  const amp = rays.map((r) => 0.42 * (0.6 + 0.4 * Math.sin(t * r.rate * 1.7 + r.ph)));
  const inv = rays.map((r) => 1 / r.w);
  wall.shade(GC, GR, (u, v) => {
    const fade = Math.pow(1 - v, 1.6);
    if (fade < 0.03) return 0;
    let l = 0;
    for (let i = 0; i < sway.length; i++) {
      const d = (u - sway[i] - v * 0.3) * inv[i];
      if (d > -3 && d < 3) l += Math.exp(-d * d) * amp[i];
    }
    return Math.max(0, l * fade - 0.08);
  }, { color: [150, 230, 240] });

  // Caustics: bright ripples just under the surface, drifting sideways.
  for (let r = 0; r < caustic.length; r++) {
    const off = Math.floor(t * (3 + r) + r * 11) % 64;
    wall.text(0, r, caustic[r].slice(off, off + W), { color: rgb([170, 240, 255], 0.9 - r * 0.18) });
  }

  // Seabed and kelp: kelp is a chain of ( and ) that sways more toward its tip.
  const bedT = [], bedB = [];
  for (let c = 0; c < W; c++) { bedT[c] = bed[c]; bedB[c] = H - 1; }
  wall.columns(0, bedT, bedT, { level: 0.35, color: [70, 90, 90] });
  bedT.forEach((v, c) => { bedT[c] = v + 1; });
  wall.columns(0, bedT, bedB, { level: 0.1, color: [40, 50, 55] });
  const kelpLo = layer(), kelpHi = layer();
  for (const k of kelp) {
    for (let s = 0; s < k.h; s++) {
      const f = s / k.h;
      const sway = Math.sin(t * 0.8 + k.ph + s * 0.15) * 3 * f * f;
      (f < 0.5 ? kelpLo : kelpHi).put(k.x + sway, bed[k.x] - 1 - s, s % 2 === 0 ? "(" : ")");
    }
  }
  kelpLo.flush([50, 150, 100]);
  kelpHi.flush([40, 110, 80]);

  // Jellyfish: a pulsing dome and swaying tentacles. They drift up, wrap around, and
  // swim away from the pointer.
  for (const j of jellies) {
    const pulse = 0.5 + 0.5 * Math.sin(t * 2.2 + j.ph);
    j.vy += (-1.2 - 2.5 * pulse - j.vy) * Math.min(1, dt * 2);
    j.vx *= 1 - Math.min(1, dt * 0.8);
    if (e.mouse) {
      const dx = j.x - e.mouse.x, dy = (j.y - e.mouse.y) * 2;
      const d2 = dx * dx + dy * dy;
      if (d2 < 400) { const k = (400 - d2) / 400 * 30 * dt; const d = Math.sqrt(d2) + 0.01; j.vx += dx / d * k; j.vy += dy / d * k * 0.5; }
    }
    j.x += j.vx * dt;
    j.y += j.vy * dt;
    if (j.y < -10) { j.y = BED + 4; j.x = W * Math.random(); }
    if (j.x < -10) j.x = W + 9; else if (j.x > W + 10) j.x = -9;
    // Bell: a dome outline (a circle squeezed by the cell shape), a faint inside, and a
    // frilled rim that opens and closes with the pulse.
    const half = j.size * 2 * (1 + 0.15 * pulse);
    const rows = Math.max(2, Math.round(j.size * (1 - 0.25 * pulse)));
    const edge = layer(), inner = layer(), tent = layer();
    for (let r = 0; r < rows; r++) {
      const k = Math.sqrt(1 - Math.pow((rows - r - 0.5) / rows, 2));
      const w = Math.max(1, Math.round(half * k));
      const y = j.y - rows + r;
      if (r === 0) { for (let x = -w; x <= w; x++) edge.put(j.x + x, y, x === -w ? "." : x === w ? "." : "-"); continue; }
      edge.put(j.x - w, y, "(");
      edge.put(j.x + w, y, ")");
      for (let x = -w + 1; x < w; x++) if (hash(x * 3 + r * 7 + j.size) < 0.5) inner.put(j.x + x, y, x % 2 === 0 ? "." : ":");
    }
    for (let x = -Math.round(half); x <= Math.round(half); x++) edge.put(j.x + x, j.y, (x + Math.floor(t * 4)) % 2 === 0 ? "~" : "-");
    // Tentacles: a few wavy strands; each character leans the way its strand bends.
    for (let n = 0; n < 4; n++) {
      const tx = j.x + (n - 1.5) * half * 0.45;
      const len = 3 + j.size * 2 + (n % 2) * 3;
      for (let s = 1; s < len; s++) {
        const a = t * 2 + n * 1.7 + s * 0.45 + j.ph;
        const x = tx + Math.sin(a) * s * 0.2;
        const lean = Math.cos(a);
        tent.put(x, j.y + s, s > len - 3 ? "." : lean > 0.4 ? ")" : lean < -0.4 ? "(" : "|");
      }
    }
    inner.flush(rgb(j.c, 0.45 + 0.25 * pulse));
    tent.flush(rgb(j.c, 0.5));
    edge.flush(rgb(j.c, 0.75 + 0.25 * pulse));
    // A soft glow around the bell.
    wall.circle(j.x, j.y - rows / 2, half * 1.6, { level: 0.08 + 0.06 * pulse, color: rgb(j.c, 0.5), fill: false });
  }

  // Bubbles: rise, wobble and pop at the surface. The pointer leaves a trail.
  if (e.mouse && Math.random() < 0.5 && bubbles.length < 140) bubbles.push(newBubble(e.mouse.x, e.mouse.y));
  const bub = layer();
  for (let b = bubbles.length - 1; b >= 0; b--) {
    const p = bubbles[b];
    p.y -= p.speed * dt;
    const x = p.x + Math.sin(t * 3 + p.ph) * 0.8;
    if (p.y < 1) {
      if (bubbles.length > 40) bubbles.splice(b, 1); else bubbles[b] = newBubble(Math.random() * W, BED - 1);
      continue;
    }
    bub.put(x, p.y, p.big ? "O" : p.speed > 6 ? "o" : ".");
  }
  bub.flush([190, 240, 255]);
}

function click(e) {
  for (let n = 0; n < 24; n++) bubbles.push(newBubble(e.x + (Math.random() - 0.5) * 6, e.y + Math.random() * 2));
}

module.exports = { setup, frame, click };
