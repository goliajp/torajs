"use strict";
const wrap = function (require, module, exports) {
  module.exports = require("./b.cjs");
};
const m = JSON.parse("{\"exports\": {}}");
wrap((s) => "fake:" + s, m, m.exports);
module.exports.inner = m.exports;
module.exports.real = require("./b.cjs");
