"use strict";
console.log("b body");
const a = require("./a.cjs");
console.log("b sees a", Object.keys(a).join(","));
exports.b1 = 1;
exports.b2 = a.a1;
