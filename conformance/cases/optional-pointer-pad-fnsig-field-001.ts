// An object field typed as a function with optional string, array or
// object parameters, called with them left out: each binds undefined.
function r(x: { g: (s?: string) => string }) {
  return x.g();
}
function sLen(s?: string): string {
  return s === undefined ? "undef" : "len" + s.length;
}
console.log(r({ g: sLen }), r({ g: (s?: string) => s ?? "dflt" }));
function a(x: { g: (n: number, xs?: number[]) => number }) {
  return x.g(3) + x.g(4, [1, 2]);
}
function aLen(n: number, xs?: number[]): number {
  return xs === undefined ? n * 100 : n + xs.length;
}
console.log(a({ g: aLen }));
type P = { k: number };
function o(x: { g: (p?: P, q?: string) => string }) {
  return x.g() + "|" + x.g({ k: 7 });
}
function pq(p?: P, q?: string): string {
  return (p?.k ?? "nop") + ":" + (q ?? "noq");
}
console.log(o({ g: pq }));
