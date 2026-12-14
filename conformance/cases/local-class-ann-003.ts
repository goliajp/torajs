// the local class as a heritage type argument, a call type argument and an `as` target
class A { k = 1; }
class Box<T> { v!: T; }
function id<T>(x: T): T { return x; }
function f1(): number {
  class A { m = 10; }
  class B extends Box<A> {}
  const b = new B();
  b.v = new A();
  const a = id<A>(new A());
  const c = (b.v as A).m;
  return b.v.m + a.m + c;
}
function f2(): number {
  class A { m = 100; }
  class B extends Box<A> {}
  const b = new B();
  b.v = new A();
  return b.v.m + id<A>(new A()).m;
}
console.log(f1(), f2(), new A().k);
