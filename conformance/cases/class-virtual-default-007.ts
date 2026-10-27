// An override's own default seen by the body passes that run after it
// moves: a closure that captures and changes the parameter, a
// generator method, a destructured parameter, `arguments`, a `var`
// redeclaring the parameter, and an arrow default.
class C {
  t(x: number = 6): number {
    return x;
  }
  *g(x: number = 6) {
    yield x;
    yield x + 1;
  }
  d({ a }: { a: number } = { a: 1 }): number {
    return a;
  }
  n(x: number = 6): number {
    return arguments.length * 100 + x;
  }
  v(x: number = 6): number {
    return x;
  }
  f(g: () => number = () => 1): number {
    return g();
  }
}
class D extends C {
  t(x: number = 13): number {
    const bump = () => {
      x++;
    };
    bump();
    return x;
  }
  *g(x: number = 13) {
    yield x;
  }
  d({ a }: { a: number } = { a: 2 }): number {
    return a * 10;
  }
  n(x: number = 13): number {
    return arguments.length * 1000 + x;
  }
  v(x: number = 13): number {
    var x;
    return x;
  }
  f(g: () => number = () => 2): number {
    return g() * 10;
  }
}
const b: C = new D();
const c: C = new C();
console.log(b.t(), b.t(1), c.t());
console.log([...b.g()], [...c.g()], [...b.g(1)]);
console.log(b.d(), c.d(), b.d({ a: 5 }));
console.log(b.n(), b.n(1), b.n(undefined), c.n());
console.log(b.v(), b.v(2), c.v());
console.log(b.f(), c.f(), b.f(() => 5));
