const wall = require("./wall.js");
const user = require("./mod.js");
module.exports = {
  __run(name, arg) {
    wall.__take();
    const f = user[name];
    const ret = typeof f === "function" ? f(arg) : null;
    return [ret === undefined ? null : ret, wall.__take()];
  },
};
