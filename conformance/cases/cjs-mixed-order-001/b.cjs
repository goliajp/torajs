"use strict";
console.log("b.cjs body");
const c = require("./c2.cjs");
console.log("b.cjs after require c2.cjs", c.c);
exports.b = "B";
