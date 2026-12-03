// A typed class field declared without an initializer holds undefined
// until it is assigned, in a base class, a subclass and a class with a
// generator method.
class A {
  n: number;
  s: string;
  xs: number[];
}
class B extends A {
  m: string;
}
class W {
  ys: string[];
  *each(): Generator<number> {
    yield 1;
  }
}
const a = new A();
console.log(a.n === undefined, typeof a.n, a.s === undefined, a.xs === undefined);
const b = new B();
console.log(b.m === undefined, b.n === undefined, typeof b.xs);
const w = new W();
console.log(w.ys === undefined, [...w.each()].length);
a.n = 4;
console.log(a.n);
