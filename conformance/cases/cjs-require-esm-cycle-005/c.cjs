"use strict";
console.log("c body");
let first;
for (let i = 0; i < 2; i++) {
  try {
    require("./e.mjs");
    console.log("no error");
  } catch (x) {
    console.log(i, x === first, String(x));
    first = x;
  }
}
