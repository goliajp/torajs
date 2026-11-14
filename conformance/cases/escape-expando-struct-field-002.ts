// Struct arguments with an `any` field under a typed field of the
// parameter: extra fields, a string result, a nested struct, a plain
// any value, and a fitting argument to the same callee.
const e = { k: 7 };
(e as any).tag = "t";
const h = { b: e, n: 2 };
function f(o: { b: { k: number }; n: number }): number {
  return o.b.k + o.n;
}
function s(o: { b: { k: number } }): string {
  return "k=" + o.b.k;
}
const q: { b: { k: number } } = { b: e };
function deep(o: { x: { b: { k: number } } }): number {
  return o.x.b.k;
}
console.log(f(h), s({ b: e }), q.b.k, deep({ x: { b: e } }));
const m: any = { k: 9 };
console.log(f({ b: m, n: 1 }), f({ b: { k: 3 }, n: 1 }));
