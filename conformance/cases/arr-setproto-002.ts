// for-in over a chain of two re-parented arrays: every own key of a
// nearer level, enumerable or not, shadows a deeper one

const p: any = { 0: "x", length: 9, t: 1 };
const base: any[] = ["b0", "b1"];
Object.setPrototypeOf(base, p);
const k: any[] = [, , "k2"];
Object.setPrototypeOf(k, base);
const keys: string[] = [];
for (const key in k) keys.push(key);
console.log(keys.join(","));
console.log(k[0], k[1], k[2], k[3], (k as any).t, k.length);

// an unannotated array reads an out-of-range index and answers `in`
// through its new parent
const xs = [1, 2, 3];
Object.setPrototypeOf(xs, { 5: 50, 1: 99 });
let j = 5;
console.log(xs[5], xs[j], 5 in xs, 1 in xs, xs[1], 7 in xs, xs[7]);
const xk: string[] = [];
for (const key in xs) xk.push(key);
console.log(xk.join(","));

// a named read on a typed array runs a parent getter against the array
const gp: any = {};
Object.defineProperty(gp, "g", {
  get(this: any) {
    return "len=" + this.length;
  },
});
const ga: number[] = [1, 2];
Object.setPrototypeOf(ga, gp);
console.log((ga as any).g, (ga as any).nope);
const gn: number[] = [4];
Object.setPrototypeOf(gn, null);
console.log((gn as any).g);
