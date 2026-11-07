"use strict";
function base(p) {
  return p.slice(p.lastIndexOf("/") + 1);
}
exports.base = base(__filename);
exports.dirOk = __dirname === __filename.slice(0, __filename.lastIndexOf("/"));
exports.abs = __filename.startsWith("/");
exports.types = typeof __filename + " " + typeof __dirname;
exports.dir = __dirname;
exports.again = function () {
  return base(__filename);
};
