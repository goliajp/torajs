// §9.1.1.1.5: a sloppy write to a function expression's own name (an
// immutable binding) is silently ignored, and the top-level binding of
// the same name is left alone.
let g = 1;
g = 2;
const h = function* g() {
  g = 5;
  yield typeof g;
};
console.log("gen", h().next().value, g);
function a(f = function* g() { g = 6; yield typeof g; }) {
  return f().next().value;
}
console.log("gen-default", a(), g);
const ag = async function* g() {
  g = 7;
  yield typeof g;
};
ag().next().then((r) => console.log("async-gen", r.value, g));
const nf = function g() {
  g = 8;
  return typeof g;
};
console.log("fn", nf(), g);
