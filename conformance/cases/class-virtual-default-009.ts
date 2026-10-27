// An override's moved default and a body `var` of the same name: the
// parameters live in their own environment (§10.2.11 step 28), so a
// closure made in the parameter list keeps the parameter, while the
// body's `var` starts as a copy of it and moves on its own.
class A {
  m(x: number = 1, f: () => number = () => x): number {
    var x = 5;
    return f();
  }
  n(x: number = 1, f: () => number = () => x): number {
    var x;
    const r = f();
    x = 9;
    return r * 100 + x + f();
  }
}
class B extends A {
  m(x: number = 2, f: () => number = () => x): number {
    var x = 5;
    return f();
  }
  n(x: number = 2, f: () => number = () => x): number {
    var x;
    console.log(x);
    x = 9;
    return f() * 100 + x;
  }
}
const b: A = new B();
const a: A = new A();
console.log(b.m(), a.m(), b.m(7), a.m(7));
console.log(b.n(), a.n(), b.n(3), a.n(3));
