"use strict";
console.log("a body");
exports.name = "a";
const names = ["./b.cjs", "./c.cjs"];
exports.kids = names.map((n) => require(n));
exports.again = function () {
  return require(__dirname + "/b.cjs");
};
exports.data = require("./" + "d.json");
exports.miss = function (n) {
  return require(n);
};
