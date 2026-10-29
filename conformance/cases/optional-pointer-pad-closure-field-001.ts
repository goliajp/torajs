// A capturing closure stored in an object field, called with its
// optional string, array or object parameters left out.
function mk(tag: string) {
  return {
    s: (v?: string) => tag + (v === undefined ? "-u" : "-" + v.length),
    a: (xs?: number[]) => tag + (xs ?? [9]).length,
    o: (p?: { k: number }) => tag + (p?.k ?? "none"),
  };
}
const m = mk("t");
console.log(m.s(), m.s("abc"), m.a(), m.a([1, 2]), m.o(), m.o({ k: 4 }));
function viaParam(x: { f: (s?: string) => string }) {
  return x.f();
}
const pre = "p";
console.log(viaParam({ f: (s?: string) => pre + (s ?? "!") }));
