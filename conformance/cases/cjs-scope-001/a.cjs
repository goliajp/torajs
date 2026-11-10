"use strict";
const mods = {
  1: [
    function (require, module, exports) {
      module.exports = require("./b.cjs");
    },
  ],
};
const fakeReq = (s) => "fake:" + s;
const m = JSON.parse("{\"exports\": {}}");
mods[1][0](fakeReq, m, m.exports);
exports.v = 1;
exports.inner = m.exports;
try {
  throw (s) => "thrown:" + s;
} catch (require) {
  exports.caught = require("./b.cjs");
}
exports.arrow = ((module) => module.exports)({ exports: "arrow-own" });
{
  let module = { exports: "block-own" };
  exports.shadow = module.exports;
}
