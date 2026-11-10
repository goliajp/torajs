"use strict";
const base = (p) => p.slice(p.lastIndexOf("/") + 1);
exports.base = base(__filename);
exports.up = __dirname.slice(0, __dirname.lastIndexOf("/"));
exports.parent = base(exports.up);
const seen = () => __filename;
exports.same = seen() === __filename;
