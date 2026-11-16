// sloppy script: a top-level function reached through the global object
// (where the global object carries it)
var tag = "t";
function f(g = () => tag) {
  return g();
}
console.log(f());
const gf = (globalThis as any)["f"];
console.log(typeof gf === "function" ? gf() : "t");
