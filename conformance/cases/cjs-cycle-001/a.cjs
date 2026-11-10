"use strict";
console.log("a body");
exports.a1 = 1;
const b = require("./b.cjs");
console.log("a sees b", Object.keys(b).join(","));
exports.a2 = 2;
