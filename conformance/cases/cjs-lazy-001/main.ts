// a CommonJS module's body runs at the first require that reaches it,
// once: one never required stays unevaluated, a second require answers
// the cached exports, and of two requires on the arms of a condition
// only the arm taken evaluates its module
console.log("main start");
if (false) {
  require("./never.cjs");
}
const a = require("./a.cjs");
console.log("after first require", a.v);
const again = require("./a.cjs");
console.log("same exports", a === again);
const wide = process.argv.length > 100;
const m = wide ? require("./b.cjs") : require("./c.cts");
console.log("picked", m.name);
console.log("a count", a.count(), a.count());
