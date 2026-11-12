// a module function spelled like a global (`parseInt`) stays the user's;
// builtin statics in typed and untyped slots, spread and reassigned
function parseInt(s: string, r: number): number {
  return s.length * 100 + r;
}
const pi: (s: string, r: number) => number = parseInt;
console.log(pi("ab", 3));
const a2 = Object.assign;
const o: any = {};
a2(o, { k: 4 });
console.log(o.k);
const fl: (x: number) => number = Math.floor;
console.log(fl(2.7));
const arr = [3, 1, 2];
const mx: (...xs: number[]) => number = Math.max;
console.log(mx(...arr));
const fe: (s: string) => any = JSON.parse;
console.log(fe("[1,2]").length);
let ia: (v: any) => boolean = Array.isArray;
ia = (v: any) => false;
console.log(ia([]));
// a number result keeps its fraction through the typed slot
const nf: (s: string) => number = Number.parseFloat;
console.log(nf("2.25"));
const sq: (x: number) => number = Math.sqrt;
console.log(sq(2));
let pf: (s: string) => number = parseFloat;
console.log(pf("4.5"), pf("x"));
function local(): void {
  const pf4: (s: string) => number = parseFloat;
  console.log(pf4("1.5"));
}
local();
// the typed slot holds the builtin itself: identity, length, name, and as
// a callback to an array method
console.log(fl === Math.floor, sq === Math.sqrt, mx === Math.max, nf === pf);
console.log(fl.length, mx.length, nf.length, pf.length);
console.log(fl.name, mx.name, nf.name, pf.name);
console.log([1.5, 2.7].map(fl).join(","), ["4.5", "x1"].map(pf).join(","));
