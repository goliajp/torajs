// A type parameter fixed by the arguments at its bare positions: by a
// literal, or by a name whose declared type no narrowing changes, read
// through the scopes the call sees; the arrow argument takes it.
function eachTwice<T>(v: T, f: (x: T, i: number) => void): void {
  f(v, 0);
  f(v, 1);
}
// two functions each declare an `s`, one annotated and one not
function a(): void {
  const s: string = "ab";
  eachTwice(s, (x, i) => console.log("a", x.length + i));
}
function b(): void {
  let s = [1, 2, 3].map((n) => n * 2);
  eachTwice(s, (x, i) => console.log("b", x.length, x[i]));
}
a();
b();
// a lifted arrow's parameter named like a module binding
const k: string = "mod";
[5].forEach((k) => eachTwice(k, (x, i) => console.log("k", x + i)));
console.log(k);
// a rest target
function spread<T>(v: T, f: (...xs: T[]) => void): void {
  f(v, v);
}
const n: number = 6;
spread(n, (p, q) => console.log("spread", p + q));
// an optional parameter in the target
function opt<T>(v: T, f: (x: T, i?: number) => void): void {
  f(v);
  f(v, 2);
}
const w: string = "w";
opt(w, (x, i) => console.log("opt", x.toUpperCase(), i === undefined ? "none" : i + 1));
// an arrow with fewer parameters than the target
eachTwice(n, (x) => console.log("few", x * 3));
// several bare positions whose arguments differ
function both<T>(p: T, q: T, f: (x: T) => void): void {
  f(p);
  f(q);
}
const xs: number[] = [1, 2];
const ys: Array<number> = [3];
both(xs, ys, (x) => console.log("arrs", x.length));
both(n, 2, (x) => console.log("nums", x + 1));
function pick(c: number): number | undefined {
  return c > 0 ? 9 : undefined;
}
const m: number | undefined = pick(Number(process.argv.length));
both(n, m, (x) => console.log("maybe", x === undefined ? "u" : x + 1));
// a generic method fixes its type parameter the same way
class Runner {
  each<T>(v: T, f: (x: T) => void): void {
    f(v);
  }
}
const r = new Runner();
r.each(w, (x) => console.log("method", x.length, x + "!"));
let u: string | number = "u";
u = 12;
r.each(u, (x) => console.log("method", typeof x, x));
