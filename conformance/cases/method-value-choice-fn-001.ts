// A choice between a method value and a top-level function, stored
// into a function-typed binding, calls whichever arm ran: the method
// with its defaults, the function as written.
class C {
  m(x: number): number { return x + 10; }
  static s(x: number): number { return x * 3; }
  t(x: number = 5): number { return x + 1; }
  static u(x: number = 7): number { return x * 3; }
}
function g(x: number): number { return x * 2; }
function g2(x?: number): number { return (x ?? 100) * 2; }
const yes = process.argv.length < 100;

const f: (x: number) => number = yes ? new C().m : g;
const f2: (x: number) => number = !yes ? new C().m : g;
const f3: (x: number) => number = yes ? g : new C().m;
console.log(f(1), f2(1), f3(1));
const h: (x: number) => number = yes ? C.s : g;
const h2: (x: number) => number = !yes ? C.s : g;
console.log(h(4), h2(4));

const d: (x?: number) => number = yes ? new C().t : g2;
const d2: (x?: number) => number = !yes ? new C().t : g2;
console.log(d(), d(1), d2(), d2(1));
const e: (x?: number) => number = yes ? C.u : g2;
const e2: (x?: number) => number = !yes ? C.u : g2;
console.log(e(), e(2), e2(), e2(2));

const mv: ((x: number) => number) | undefined = yes ? undefined : new C().m;
const n: (x: number) => number = mv ?? g;
console.log(n(6));

function main(): void {
  const p: (x: number) => number = yes ? new C().m : g;
  const q: (x?: number) => number = !yes ? new C().t : g2;
  const r: (x?: number) => number = yes ? new C().t : g2;
  console.log(p(10), q(), q(3), r(), r(3));
  let s: (x: number) => number = yes ? g : new C().m;
  console.log(s(10));
  s = !yes ? g : new C().m;
  console.log(s(10));
}
main();
