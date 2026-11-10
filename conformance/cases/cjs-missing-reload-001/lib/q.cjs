"use strict";
console.log("q body");
exports.again = function () {
  return require("./x.cjs");
};
