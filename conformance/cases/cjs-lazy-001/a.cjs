"use strict";
console.log("a body");
var n = 0;
function count() {
  n = n + 1;
  return n;
}
exports.v = 7;
exports.count = count;
