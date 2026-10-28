// Strict tail calls that pass their own parameters on: a heap value
// the first caller holds, a string, and parameters whose default is a
// number, a boolean, null or a string literal, through an `any`
// binding and through a call's result, 200k rounds deep. A
// parameter whose default is a fresh object is the frame's own when
// the default runs, so that chain stays shallow; its answers must
// still be right.
const DEPTH = 200000;

let heap: any = function (n: any, k: any): any {
  if (n === 0) return k.tag + ":" + k.list.length;
  return heap(n - 1, k);
};
console.log(heap(DEPTH, { tag: "heap", list: [1, 2, 3] }));

let str: any = function (n: any, s: any, t: any): any {
  if (n === 0) return s + t;
  return n > 0 && str(n - 1, s, t);
};
console.log(str(DEPTH, "left-", "right"));

let dflt: any = function (n: any, a: any = 5, b: any = true, c: any = null, d: any = "dflt"): any {
  if (n === 0) return [a, b, c, d].join("|");
  return (n, dflt(n - 1, a, b, c, d));
};
console.log(dflt(DEPTH), dflt(DEPTH, 6), dflt(DEPTH, 7, false, "c", "e"));

let viaHeld = function (n: any, s: any = "held"): any {
  if (n === 0) return s;
  return (n % 2 === 0 ? null : undefined) ?? getHeld()(n - 1, s);
};
function getHeld(): any {
  return viaHeld;
}
console.log(viaHeld(DEPTH), viaHeld(DEPTH, "given"));

let objDflt: any = function (n: any, box: any = { hits: 0 }): any {
  box.hits += 1;
  if (n === 0) return box.hits;
  return objDflt(n - 1, box);
};
console.log(objDflt(1000), objDflt(1000, { hits: 100 }));
