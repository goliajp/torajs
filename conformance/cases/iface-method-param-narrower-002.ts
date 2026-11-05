// An `undefined` the interface passes to a method whose parameter admits
// only `null` reaches the body as it is: past the `null` test it flows on
// into a parameter that admits no nullish member and throws where that
// reads it, and `typeof` reads it as `undefined`. A cast of the method to
// the interface's face calls it the same way.
type Nd = { n: number };
function g(n: Nd): number {
  return n.n;
}
interface I {
  f(x: Nd | null | undefined): number;
  t(x: Nd | null | undefined): string;
}
class C implements I {
  f(x: Nd | null): number {
    if (x === null) return -1;
    return g(x);
  }
  t(x: Nd | null): string {
    return typeof x;
  }
}
const i: I = new C();
console.log(i.f({ n: 5 }), i.f(null));
try {
  console.log(i.f(undefined));
} catch (e) {
  console.log(e instanceof TypeError);
}
console.log(i.t({ n: 1 }), i.t(null), i.t(undefined));
const c = new C();
const h = c.f as (x: Nd | null | undefined) => number;
console.log(h({ n: 7 }), h(null));
try {
  console.log(h(undefined));
} catch (e) {
  console.log(e instanceof TypeError);
}
const tt = c.t as (x: Nd | null | undefined) => string;
console.log(tt(undefined), tt(null));
