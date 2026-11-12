"use strict";
exports.keep = "first";
const first = module.exports;
function churn(n) {
  for (let i = 0; i < n; i++) {
    module.exports = { i: i, tag: "v" + (i % 7) };
  }
}
churn(300000);
module.exports.first = first;
