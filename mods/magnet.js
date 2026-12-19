// Example: a custom reaction. The mouse pulls the picture in like a magnet instead of
// pushing it away, and a click writes "hello" where you clicked.
const wall = require("./wall");
let notes = [];

module.exports = {
  setup(e) {
    return { source: "plasma", style: { preset: "classic", threshold: 0.15, gamma: 1.3 }, reactions: false };
  },
  frame(e) {
    if (e.mouse) wall.push(e.mouse.x, e.mouse.y, 10, -1.5);
    notes = notes.filter((n) => e.t - n.t < 3);
    for (const n of notes) wall.text(n.x - 2, n.y, "hello", { color: "#ffffff" });
  },
  click(e) {
    notes.push({ x: e.x, y: e.y, t: e.t });
  },
};
