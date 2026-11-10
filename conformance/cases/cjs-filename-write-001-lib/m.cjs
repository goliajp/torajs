"use strict";
for (__filename of [1, 2]) {
}
exports.a = typeof __filename + " " + __filename;
for (__dirname in { k: 1 }) {
}
exports.b = __dirname;
[__dirname] = [5];
exports.c = typeof __dirname + " " + __dirname;
({ k: __filename } = { k: "z" });
exports.d = __filename;
