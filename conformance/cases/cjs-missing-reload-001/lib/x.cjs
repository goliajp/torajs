"use strict";
const q = require("./q.cjs");
const count = require("./count.cjs");
count.n++;
console.log("x body", count.n, typeof q.again);
if (count.n === 1) {
  throw new Error("x fails on its first run");
}
require("./absent.cjs");
