// A value-returning closure handed to a `=> void` position may be let
// into a slot whose calls read the return: a `=> any` binding, a
// `=> unknown` parameter and a `=> any` return. Each call there
// answers the value the body returns, and the allocations after it do
// not disturb it; a call through the void slot itself still discards.
function viaLet(f: () => void) {
  f();
  const g: () => any = f;
  const r = g();
  const junk = ["q", "r", "s"];
  console.log("let", r, junk.length);
}
function viaUnknown(h: () => unknown) {
  const r = h();
  const junk = { k: "zz" };
  console.log("unknown", r, junk.k);
}
function handOn(f: () => void) { f(); viaUnknown(f); }
function wrap(f: (x: number) => void): (x: number) => any { return f; }
let n = 0;
viaLet(() => ["v" + (++n), "w" + n]);
handOn(() => ({ tag: "obj" + (++n) }));
const w = wrap((x) => "s" + x + n);
const wr = w(3);
const filler = ["a", "b"].join("-");
console.log("ret", wr, filler);
for (let i = 0; i < 3; i++) {
  viaLet(() => [i, i * 2]);
  handOn(() => "it" + i);
}
console.log("n", n);
