// A value-returning closure handed to a `=> void` position and then to
// a generic whose callback slot is instantiated at `unknown` / `any`:
// the specialization's call reads the return, and answers the value.
function apply<R>(g: () => R): R { return g(); }
function call2<A, R>(g: (a: A) => R, a: A): R { return g(a); }
function viaGeneric(f: () => void, f2: (x: number) => void) {
  f();
  const r = apply<unknown>(f);
  const junk = ["j1", "j2"];
  console.log("generic", r, junk.length);
  const r2 = call2<number, any>(f2, 5);
  const junk2 = ["j1", "j2"];
  console.log("generic2", r2, junk2.length);
}
function each(xs: number[], f: (x: number) => void) { for (const x of xs) f(x); }
let n = 0;
viaGeneric(() => ["g" + (++n)], (x) => ["h" + x]);
viaGeneric(() => ({ k: "o" + (++n) }), (x) => "s" + x);
for (let i = 0; i < 3; i++) {
  viaGeneric(() => "it" + i, (x) => [x + i]);
}
let total = 0;
each([1, 2, 3], (x) => { total += x; return [x, x]; });
console.log("total", total, n);
