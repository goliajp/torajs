// A function argument of another face handed to a closure reached
// through a receiver: `this` in a method, a parameter typed by an
// interface, and a field typed `any`.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function pick(): Op {
  return (n, f) => f(n);
}

class K {
  g: Op;
  constructor() {
    this.g = pick();
  }
  run() {
    return this.g(1, (x) => x + 1);
  }
}
console.log(new K().run());

interface I {
  g: Op;
  tag: string;
}
function call(o: I) {
  return o.g(1, (x) => x + 1);
}
const lit: I = { g: pick(), tag: "a" };
class C implements I {
  g = pick();
  tag = "c";
}
console.log(call(lit), call(new C()), lit.tag);

function* viaIface(o: I) {
  yield 0;
  const r = o.g(3, (x) => x * x);
  yield r;
}
const it = viaIface(lit);
it.next();
console.log(it.next().value);

const loose: any = { g: pick() };
class H {
  h: any = pick();
}
function* viaAny() {
  yield loose.g(1, (x) => x + 1);
  yield new H().h(4, (x) => x - 1);
}
const got: number[] = [];
for (const v of viaAny()) got.push(v);
console.log(got.join(","));
