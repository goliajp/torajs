"use strict";
const seen = [];
const fr = new FinalizationRegistry((held) => {
  seen.push(held);
  // the two cleanups may run in either order
  if (seen.length === 2) console.log("cleanup", seen.sort().join(", "));
});
const x = { name: "x" };
exports.x = x;
x.e = exports;
fr.register(exports, "initial exports");
fr.register(x, "x");
module.exports = function f() {
  return fr;
};
