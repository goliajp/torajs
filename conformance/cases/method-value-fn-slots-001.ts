// A method value stored into a function-typed object field, an array
// element of a function type, or returned from a function typed to
// return one is still the method: a call of it binds the defaults.
const K = 3;
class C {
  t(x = 1) { return x + 1; }
  u(x: number, y: number = K) { return x * y; }
  static s(x: number = K * 2) { return x - 1; }
}
type Ops = { a: (x?: number) => number; b: (x: number, y?: number) => number };
const ops: Ops = { a: new C().t, b: new C().u };
console.log(ops.a(), ops.a(7), ops.b(2), ops.b(2, 5));
const fs: ((x?: number) => number)[] = [new C().t, C.s];
console.log(fs[0](), fs[1](), fs[0](9), fs[1](9));
fs.push(new C().t);
console.log(fs.map((f) => f()).join(","));
function pick(i: number): (x?: number) => number {
  return i === 0 ? new C().t : C.s;
}
console.log(pick(0)(), pick(1)(), pick(1)(2));
function mk(): (x: number, y?: number) => number { return new C().u; }
console.log(mk()(4), mk()(4, 2));
function main() {
  const local: Ops = { a: C.s, b: new C().u };
  console.log(local.a(), local.b(10), local.a(undefined));
}
main();
