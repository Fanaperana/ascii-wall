// Moon peak: snowy mountains under a large moon, mist in the valley, a forest ridge with
// cabin lights, and falling snow. Move the mouse to shift your point of view. Click to
// send a shooting star across the sky.
//
// In the overlay the brighter mark wins, not the last one drawn, so this mod works out
// which layer is in front for each column and draws only that part. Whole bands go out
// as one wall.columns call, and whole rows as one wall.text call.
const wall = require("./wall");

const PAD = 16; // extra columns on each side, for parallax
const RAMP = " .:-=+*#%@";
let W = 0, H = 0;
let far = [], mid = [], near = [], trees = [], stars = [], moon = [], cabins = [];
let view = 0; // eased parallax, -1..1
let shooting = [];
let MX = 0, MY = 0, R = 0; // moon center and radius in rows

function hash(n) {
  const s = Math.sin(n * 12.9898 + 78.233) * 43758.5453;
  return s - Math.floor(s);
}

function ridge(x, base, amp, freq, seed) {
  let h = 0, a = 1, f = freq;
  for (let o = 1; o <= 4; o++) {
    h += a * wall.noise(x * f, seed + o * 7.1, 0);
    a *= 0.5;
    f *= 2.1;
  }
  return base - amp * h;
}

const rgb = (c, k) => [Math.floor(c[0] * k), Math.floor(c[1] * k), Math.floor(c[2] * k)];
const glyph = (level) => RAMP[Math.max(1, Math.min(RAMP.length - 1, Math.round(level * (RAMP.length - 1))))];
const blank = () => new Array(W).fill(" ");

function setup(e) {
  W = e.cols;
  H = e.rows;
  far = []; mid = []; near = []; trees = []; stars = []; moon = []; cabins = [];
  for (let c = -PAD; c <= W + PAD; c++) {
    const i = c + PAD;
    far[i] = ridge(c, H * 0.56, H * 0.12, 0.02, 11);
    const p = (c - W * 0.55) / (W * 0.14);
    mid[i] = ridge(c, H * 0.7, H * 0.06, 0.035, 12) - H * 0.44 * Math.exp(-p * p);
    near[i] = ridge(c, H * 0.84, H * 0.035, 0.07, 13);
    trees[i] = hash(c * 3.3) > 0.45 ? 1 + Math.floor(hash(c * 5.1) * 3) : 0;
  }
  const n = Math.floor(W * H * 0.009);
  for (let s = 1; s <= n; s++) {
    stars.push({ x: Math.floor(hash(s * 3.1) * W), y: Math.floor(hash(s * 7.7) * H * 0.6), p: hash(s * 1.3) });
  }
  // The moon's face is fixed: one glyph per cell.
  MX = W * 0.6; MY = H * 0.3; R = H * 0.17;
  for (let y = Math.floor(MY - R); y <= Math.ceil(MY + R); y++) {
    const cells = [];
    for (let x = Math.floor(MX - 2 * R); x <= Math.ceil(MX + 2 * R); x++) {
      const dx = (x + 0.5 - MX) / (2 * R), dy = (y + 0.5 - MY) / R;
      const d2 = dx * dx + dy * dy;
      if (d2 <= 1) {
        const crater = Math.max(0, wall.noise(x * 0.18, y * 0.36, 4)) * 0.5;
        cells.push([x, glyph(0.97 - 0.2 * d2 - crater)]);
      }
    }
    moon.push([y, cells]);
  }
  for (let k = 0; k < 8; k++) cabins.push({ x: Math.floor(W * (0.15 + hash(k + 40) * 0.22)), dy: 1 + Math.floor(hash(k + 50) * 4), p: hash(k + 60) });
  return {
    source: "none",
    style: { ramp: RAMP, threshold: 0, gamma: 1, shimmer: 0.12, tint: "vivid" },
    particles: { kind: "snow", count: 220, color: "#dfe8ff", speed: 0.6 },
    fps: 24,
  };
}

function frame(e) {
  const t = e.t, dt = e.dt;
  const target = e.mouse ? (e.mouse.x / W - 0.5) * 2 : 0;
  view += (target - view) * Math.min(1, dt * 2.5);
  const shift = (d) => Math.floor(view * d + 0.5);
  const s1 = shift(1), sf = shift(3), sm = shift(7), sn = shift(14);

  const top = [], nearTop = [];
  const fT = [], fB = [], fbT = [], fbB = [], sT = [], sB = [], rT = [], rB = [], mistT = [], mistB = [], nT = [];
  const nB = [];
  const tips = blank();
  const m0 = Math.floor(H * 0.64), m1 = Math.floor(H * 0.78);
  for (let c = 0; c < W; c++) {
    const rf = Math.floor(far[c + sf + PAD]);
    const rm = Math.floor(mid[c + sm + PAD]);
    const tree = trees[c + sn + PAD];
    const rn = Math.floor(near[c + sn + PAD]) - tree;
    top[c] = Math.min(rf, rm, rn);
    nearTop[c] = rn;
    // Far range: a pale snow line, then a soft blue body down to the peaks in front.
    const fe = Math.min(rm, rn) - 1;
    fT.push(rf); fB.push(Math.min(rf, fe)); fbT.push(rf + 1); fbB.push(fe);
    // Main peaks: a snow cap on the high parts, dark rock below.
    const cap = Math.max(1, Math.floor((H * 0.6 - rm) * 0.55));
    sT.push(rm); sB.push(Math.min(rm + cap, rn) - 1);
    rT.push(rm + cap); rB.push(rn - 1);
    // Mist drifts through the valley, in front of the peaks and behind the forest.
    // Its top edge rolls with noise, so the band thins and thickens as it drifts.
    const k = (wall.noise(c * 0.04 + t * 0.08, 3, t * 0.05) + 1) / 2;
    mistT.push(Math.max(m1 - Math.floor(k * (m1 - m0)), rm + 1)); mistB.push(Math.min(m1, rn - 1));
    // Forest ridge in front: tree tips, then a dark body.
    if (tree > 0) tips[c] = "^";
    nT.push(rn + (tree > 0 ? 1 : 0)); nB.push(H - 1);
  }
  wall.columns(0, fT, fB, { level: 0.42, color: "#d6e0f4" });
  wall.columns(0, fbT, fbB, { level: 0.22, color: "#7484aa" });
  wall.columns(0, sT, sB, { level: 0.62, color: "#f0f5ff" });
  wall.columns(0, rT, rB, { level: 0.2, color: "#5a6a92" });
  wall.columns(0, mistT, mistB, { level: 0.34, color: "#8696b6" });
  wall.columns(0, nT, nB, { level: 0.25, color: "#1a2232" });

  // Moon: only the parts above the land. Halo rings have a low level, so every
  // mountain wins over them and they sit behind.
  for (const [y, cells] of moon) {
    const row = blank();
    for (const [x0, ch] of cells) {
      const x = x0 - s1;
      if (x >= 0 && x < W && y < top[x]) row[x] = ch;
    }
    wall.text(0, y, row.join(""), { color: [238, 242, 252] });
  }
  for (const [k, level] of [[1.12, 0.18], [1.3, 0.11], [1.55, 0.06]]) {
    wall.circle(MX - s1, MY, R * 2 * k, { level, color: "#a8b4d4", fill: false });
  }

  for (const s of stars) {
    const dx = (s.x + 0.5 - MX + s1) / (R * 2), dy = (s.y + 0.5 - MY) / R;
    if (s.y < top[s.x] - 1 && dx * dx + dy * dy > 2.6) {
      const b = hash(s.p * 1000 + Math.floor(t * (0.7 + s.p) + s.p * 9));
      wall.text(s.x, s.y, b > 0.93 ? "*" : b > 0.72 ? "+" : ".", { color: rgb([205, 220, 255], 0.4 + 0.6 * b) });
    }
  }

  // Tree tips and cabin lights; the cabins flicker a little.
  const tipRows = new Map();
  for (let c = 0; c < W; c++) {
    if (tips[c] === " ") continue;
    const y = nearTop[c];
    if (!tipRows.has(y)) tipRows.set(y, blank());
    tipRows.get(y)[c] = "^";
  }
  for (const [y, row] of tipRows) wall.text(0, y, row.join(""), { color: "#5f7a78" });
  for (const c of cabins) {
    const x = c.x - sn;
    if (x >= 0 && x < W && hash(c.p * 99 + Math.floor(t * 2)) > 0.1) {
      wall.text(x, nearTop[x] + c.dy, hash(c.p * 7 + Math.floor(t * 0.5)) > 0.5 ? "'" : ".", { color: "#ffc46b" });
    }
  }

  // Shooting stars: a bright head with a fading tail.
  shooting = shooting.filter((s) => t - s.t0 < 1.0);
  for (const s of shooting) {
    const a = t - s.t0;
    const hx = s.x - a * 70, hy = s.y + a * 22;
    for (let k = 1; k <= 12; k++) {
      wall.text(hx + k * 1.6, hy - k * 0.5, k < 4 ? "-" : ".", { color: rgb([200, 220, 255], 1 - k / 13) });
    }
    wall.text(hx, hy, "*", { color: "#ffffff" });
  }
}

function click(e) {
  shooting.push({ x: e.x, y: Math.min(e.y, H * 0.5), t0: e.t });
  wall.burst(e.x, e.y, 16);
}

module.exports = { setup, frame, click };
