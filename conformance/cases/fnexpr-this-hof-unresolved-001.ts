// Higher-order lanes hand a callback they cannot resolve statically (an
// element, a parameter) the thisArg (§23.1.3, §23.1.2.1, §24.1.3.5).
class E {
  n = 1;
}
const e = new E();
const fs = [
  function (this: E, x: number) {
    return this.n + x;
  },
];
const ps = [
  function (this: E, x: number) {
    return this.n < x;
  },
];
const vs = [
  function (this: E, x: number) {
    console.log("each", this.n, x);
  },
];
console.log([1, 2].map(fs[0], e).join(","));
console.log([1, 2, 3].filter(ps[0], e).join(","));
[4, 5].forEach(vs[0], e);
console.log([1, 2, 3].find(ps[0], e));
console.log([1, 2, 3].findIndex(ps[0], e));
console.log([0, 1].some(ps[0], e), [2, 3].every(ps[0], e));
console.log(Array.from([7, 8], fs[0], e).join(","));
console.log([1, 2].flatMap(fs[0], e).join(","));
const m = new Map([["k", 3]]);
const mv = [
  function (this: E, v: number, k: string) {
    console.log("map", this.n, v, k);
  },
];
m.forEach(mv[0], e);
function viaParam(f: (this: E, x: number) => number, xs: number[]): string {
  return xs.map(f, e).join(",");
}
console.log(viaParam(fs[0], [10, 20]));
// a plain callback ignores the thisArg
const plain = [(x: number) => x * 2];
console.log([3, 4].map(plain[0], e).join(","));
// absent thisArg: undefined
const u = [
  function (this: E, x: number) {
    return typeof this + x;
  },
];
console.log([1].map(u[0]).join(","));
console.log([1, 2, 3].findLast(ps[0], e), [1, 2, 3].findLastIndex(ps[0], e));
const s = new Set([9]);
const sv = [
  function (this: E, v: number) {
    console.log("set", this.n, v);
  },
];
s.forEach(sv[0], e);
const red = [
  function (this: unknown, a: number, b: number) {
    return (this === undefined ? 1 : 100) * a + b;
  },
];
console.log([1, 2].reduce(red[0], 0));
// the thisArg evaluates once, in argument order, ahead of the walk
let order = "";
function mark(tag: string): E {
  order += tag;
  return e;
}
[1, 2].forEach(vs[0], mark("t"));
console.log(order);
// without a thisArg the receiver is undefined, and each argument binds
// as the spec hands it
const tu = [
  function (this: unknown, x: number) {
    return typeof this + x;
  },
];
const tp = [
  function (this: unknown, x: number) {
    return this === undefined && x > 1;
  },
];
console.log([1, 2].map(tu[0]).join(","), [1, 2, 3].filter(tp[0]).join(","));
console.log([1, 2, 3].find(tp[0]), [1, 2].flatMap(tu[0]).join(","));
console.log(Array.from([5], tu[0]).join(","));
const ml = [
  function (this: unknown, v: number) {
    console.log("m", typeof this, v);
  },
];
new Map([["k", 6]]).forEach(ml[0]);
new Set([7]).forEach(ml[0]);
const red5 = [
  function (this: unknown, a: number, b: number) {
    return (this === undefined ? 1 : 100) * a + b;
  },
];
console.log([1, 2].reduce(red5[0], 0), [1, 2].reduceRight(red5[0], 0));
