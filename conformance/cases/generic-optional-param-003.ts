// `null` reaching the nullable half of a parameter binds no type
// variable, and leaves the call typed by what the other arguments bind.
function pick<T>(x: T | null, y: T): T {
  return x === null ? y : x;
}
const r = pick(null, 3);
console.log(r + 0.5, typeof r);
const r2 = pick(1.25, 3);
console.log(r2 + 0.5, typeof r2);
const r3 = pick(null, "s");
console.log(r3 + "!", typeof r3, r3.length);
console.log(pick(null, NaN), pick(0, 7), pick(null, -0.5) * 2);
// a nullable parameter that names no type variable
function h<T>(xs: T[], d: string | null): string {
  return xs.length + ":" + d + ":" + typeof xs[0];
}
console.log(h([1.5], null), h([1.5], "z"), h(["a", "b"], null));
function k<T>(d: number | null, xs: T[]): T {
  return xs[d === null ? 0 : d];
}
const kv = k(null, [2.5, 4]);
console.log(kv + 1, typeof kv, k(1, [2.5, 4]) + 1);
