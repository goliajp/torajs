// A struct argument holding an `any` value under a typed field, passed
// to optional parameters of callees that read through them, one with a
// short-circuit read that hands nothing on.
const e = { k: 7 };
(e as any).tag = "t";
const h = { b: e };
function g(o?: { b: { k: number } }): number {
  return o === undefined ? -1 : o.b.k;
}
function both(o: { b: { k: number } }): boolean {
  return o.b.k > 0 && o.b.k < 9;
}
console.log(g(h), g(), both(h), g({ b: { k: 3 } }));
