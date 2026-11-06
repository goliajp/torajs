// A parameter with a default binds it for every `undefined` argument
// (§10.2.11): an omitted one, a literal one, and one that is only
// `undefined` at runtime, passed by a typed call, a function value or a
// callback. Its body therefore reads it without `undefined`.
type Nd = { n: number };
function g(n: Nd): number { return n.n; }
function mu(): Nd | undefined { return undefined; }
function mn(): number | undefined { return undefined; }
function h(x: Nd | null | undefined = { n: 1 }): number {
  if (x !== null) return g(x);
  return 0;
}
console.log(h(), h(undefined), h(null), h({ n: 5 }), h(mu()));
const f = h;
function each(cb: (v: Nd | undefined) => number): string {
  return cb(mu()) + "," + cb({ n: 7 });
}
console.log(f(undefined), f(mu()), each(h), each((v) => h(v)));
class K {
  m(x: Nd | null | undefined = { n: 2 }): number {
    if (x !== null) return g(x);
    return -1;
  }
}
const k = new K();
console.log(k.m(), k.m(undefined), k.m(null), k.m(mu()), k.m({ n: 4 }));
function s(x: number | null | undefined = 7, y: string | undefined = "y"): string {
  if (x === null) return "nil" + y;
  x = x + 1;
  return x + y;
}
console.log(s(), s(undefined, undefined), s(null), s(2, "z"), s(mn()));
type M = Nd | null;
function a(x: M = { n: 3 }): number { return x === null ? -1 : g(x); }
const am: (x?: M) => number = a;
console.log(a(), a(null), am(undefined));
const ar = (x: Nd | null | undefined = { n: 8 }): number => (x === null ? 0 : g(x));
const fe = function (x: Nd | undefined = { n: 9 }): number { return g(x); };
console.log(ar(), ar(mu()), ar(null), fe(), fe(mu()), each(fe));
