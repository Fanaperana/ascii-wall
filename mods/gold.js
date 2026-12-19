// Gold leaf: warm ink with sparkles; a click throws out a ring of sparks.
// Set `source` to a picture or video next to this file, for example "ginkgo.mp4".
const wall = require("./wall");

module.exports = {
  setup(e) {
    return {
      source: "plasma",
      style: { preset: "gold", shimmer: 0.4 },
      particles: { kind: "sparkle", count: 180 },
    };
  },
  click(e) {
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2;
      wall.burst(e.x + Math.cos(a) * 6, e.y + Math.sin(a) * 3, 4);
    }
  },
};
