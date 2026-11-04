// A comparator read out of a function slot that took an `any` value is
// called through its own [[Call]], and the sort it drives stays a merge
// sort: the comparison count of a 2000-element shuffle is bounded by
// n log n, not n².
type C = (a: number, b: number) => number;
type S = (a: string, b: string) => number;
let calls = 0;
class H {
  cmp: C = (a: number, b: number) => a - b;
  scmp: S = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
}
const h = new H();
h.cmp = ((a: number, b: number) => {
  calls++;
  return a - b;
}) as any;
const n = 2000;
const xs: number[] = [];
let seed = 7;
for (let i = 0; i < n; i++) {
  seed = (seed * 1103515245 + 12345) % 2147483648;
  xs.push(seed % 100000);
}
const sorted = xs.slice().sort(h.cmp);
let ok = true;
for (let i = 1; i < n; i++) if (sorted[i - 1] > sorted[i]) ok = false;
console.log("field sorted", ok, sorted.length, calls <= n * 16);
calls = 0;
const ys = xs.toSorted(h.cmp);
console.log("toSorted", ys[0] === sorted[0], ys[n - 1] === sorted[n - 1], calls <= n * 16);
h.cmp = new Proxy((a: number, b: number) => b - a, {}) as any;
console.log("proxy desc", [0.5, 2.25, -1, 9].sort(h.cmp));
h.scmp = new Proxy((a: string, b: string) => (a < b ? 1 : a > b ? -1 : 0), {}) as any;
console.log("proxy str", ["b", "c", "a"].sort(h.scmp));
const cs: C[] = [(a: number, b: number) => a - b];
cs[0] = ((a: number, b: number) => {
  if (a === 13 || b === 13) throw new Error("thirteen");
  return a - b;
}) as any;
const zs = [40, 13, 2, 7, 1];
try {
  zs.sort(cs[0]);
} catch (e) {
  console.log("threw", (e as Error).message, zs.length, zs.slice().sort((a, b) => a - b).join());
}
h.cmp = class {} as any;
try {
  [2, 1].sort(h.cmp);
} catch (e) {
  console.log("class threw", e instanceof TypeError);
}
