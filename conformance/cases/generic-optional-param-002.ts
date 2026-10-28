// A type variable that only `null` or `undefined` reaches binds
// nothing (TS infers `unknown`): `f(undefined)` on `f<T>(x?: T)` and
// `g(null)` on `g<T>(x: T | null)` run with the value they were given.
function f<T>(x?: T): string {
  return x === undefined ? "none:" + typeof x : "got " + x + ":" + typeof x;
}
console.log(f(undefined));
console.log(f());
console.log(f(0), f(NaN), f(1.5), f("s"), f(false));
console.log(f<string>(), f<number>(undefined), f<number>(-2.25));
function g<T>(x: T | null): string {
  return x === null ? "null:" + typeof x : "x " + x;
}
console.log(g(null));
console.log(g(0), g(NaN), g(0.5), g("t"));
function id<T>(x: T | null): T | null {
  return x;
}
console.log(id(null), id(3.75), id("u"), id(null) === null);
function both<T>(x: T | null, y?: T): string {
  return "" + x + "/" + y;
}
console.log(both(null), both(null, 4.5), both(1.25), both(null, undefined));
function first<T>(xs: T[], d?: T): T | undefined {
  return xs.length > 0 ? xs[0] : d;
}
console.log(first([2.5, 3]), first<number>([]), first([], undefined), first<number>([], 0));
