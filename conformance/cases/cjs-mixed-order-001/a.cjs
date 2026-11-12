"use strict";
console.log("a.cjs body");
const e = require("./e.mjs");
console.log("a.cjs after require e.mjs", e.v);
exports.a = "A";
