"use strict";
console.log("c body");
const e = require("./other.ts");
console.log("c after require", e.v);
exports.v = e.v;
exports.dep = require("./esm.mjs").x;
