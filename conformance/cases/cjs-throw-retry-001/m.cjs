"use strict";
const c = require("./counter.cjs");
c.n = c.n + 1;
console.log("m body", c.n);
exports.partial = true;
if (c.n === 1) {
  throw new Error("first try fails");
}
exports.ok = true;
exports.tries = c.n;
