// A number-returning function that can answer `undefined` (an index
// read past the end, a find miss, an optional field) called through
// the any lane: its result must cross as `undefined`, not NaN.
const xs: number[] = [1, 2];

function oob(n: number): number {
  const a: number[] = [];
  return a[n];
}
const viaAny: any = oob;
console.log(viaAny(0), typeof viaAny(0), viaAny(0) === undefined);

function parked(n: number) {
  const a: number[] = [];
  const v = a[n];
  return v;
}
const p: any = parked;
console.log(p(3), typeof p(3));

function miss(a: number[]) {
  return a.find((v) => v > 9);
}
const m: any = miss;
console.log(m([1]), typeof m([1]), m([1, 10]));

function opt(o: { v?: number }): number | undefined {
  return o.v;
}
const o: any = opt;
console.log(o({}), o({ v: 2 }));

const z = xs[7];
const gz = () => z;
const gza: any = gz;
console.log(gza(), typeof gza());

const both: any = (i: number) => xs[i];
console.log(both(0), both(1), both(5));

function falls(f: boolean): number {
  if (f) return 1;
  return xs[9];
}
const fa: any = falls;
console.log(fa(true), fa(false), typeof fa(false));
console.log([0, 9].map((i) => viaAny(i)));
