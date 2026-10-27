// A method value held by a binding or a parameter of a function type
// is still the method: its call binds the defaults and an undefined
// receiver, at the top level, in a function, and after a store.
class C {
  t(x = 1) { return x + 1; }
  u(x: number) { return x * 2; }
}
const m: (x?: number) => number = new C().t;
const n: (x: number) => number = new C().u;
console.log(m(), m(4), n(3));
function call0(f: (x?: number) => number) { return f(); }
function call1(f: (x: number) => number) { return f(5); }
console.log(call0(new C().t), call1(new C().t), call1(new C().u));
function main() {
  const p: (x?: number) => number = new C().t;
  const q: (x: number) => number = new C().u;
  let r: (x: number) => number = (x) => x + 100;
  console.log(p(), p(9), q(2), r(1));
  r = new C().u;
  console.log(r(6));
  r = q;
  console.log(r(7));
}
main();
