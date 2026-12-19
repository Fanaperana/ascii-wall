// Sea: teal duotone waves drawn by the mod itself with a coarse shade grid.
const wall = require("./wall");

module.exports = {
  setup(e) {
    return { source: "none", style: "sea", particles: { kind: "dust", count: 60, color: "#b4f5e8" } };
  },
  frame(e) {
    const t = e.t;
    // 64 x 24 calls per frame: a JS call per cell of the full grid would cost far more.
    wall.shade(64, 24, (u, v) => {
      const horizon = 0.3;
      if (v < horizon) return 0;
      const d = (v - horizon) / (1 - horizon);
      const swell = Math.sin(u * 14 + t * 1.2 + d * 10) * 0.6 + Math.sin(u * 5 - t * 0.6 + d * 3) * 0.4;
      return 0.25 + d * 0.65 + swell * (0.15 + 0.2 * d);
    });
  },
};
