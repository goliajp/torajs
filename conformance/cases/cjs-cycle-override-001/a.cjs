"use strict";
exports.early = 1;
require("./b.cjs");
module.exports = function f() {
  return "f";
};
