// Two tests of one member, each ruling out one nullish member, narrow
// it to the inner type, in sequence or nested.
type Nd = { n: number };
type O = { f: Nd | null | undefined };
function g(x: Nd): number { return x.n; }
function h(o: O): number {
  if (o.f === undefined) return 0;
  if (o.f === null) return 1;
  return g(o.f);
}
function h2(o: O): number {
  if (o.f !== undefined) { if (o.f !== null) return g(o.f); }
  return -1;
}
console.log(h({ f: undefined }), h({ f: null }), h({ f: { n: 6 } }), h2({ f: { n: 7 } }), h2({ f: null }));
