function who() {
  return this;
}
exports.thisIsGlobal = who() === globalThis;
function remap(a) {
  a = "changed";
  return arguments[0];
}
exports.mapped = remap("orig");
function leak() {
  leaked = 42;
}
leak();
exports.implicit = globalThis.leaked;
