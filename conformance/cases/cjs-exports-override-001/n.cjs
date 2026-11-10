"use strict";
exports.first = "first";
const mod = module;
console.log("alias sees", mod.exports.first);
mod.exports = { via: "alias" };
console.log("after alias write", module.exports.via, exports.first);
