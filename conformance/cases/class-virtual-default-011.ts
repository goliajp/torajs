// An override that makes a defaulted parameter required is entered
// with whatever the call site sent: through the base, `b.t()` hands
// the override `undefined`, not the base's default (§10.2.11 binds a
// default in the function actually called, and the override has none).
class A {
  t(x: number = 6.5): number {
    console.log("A", x, typeof x);
    return x;
  }
  s(label: string = "base", n: number = 0.25): string {
    return "A:" + label + ":" + n;
  }
}
class B extends A {
  t(x: number): number {
    console.log("B", x, typeof x, x === undefined, x * 2, x + 0.5);
    return x;
  }
  s(label: string, n: number = 1.5): string {
    return "B:" + label + ":" + n + ":" + (label === undefined);
  }
}
class C extends B {
  t(x: number = -0.75): number {
    console.log("C", x, typeof x);
    return x;
  }
}
const b: A = new B();
console.log(b.t());
console.log(b.t(2.5));
console.log(b.t(0));
console.log(b.t(NaN));
console.log(b.t(undefined));
console.log(b.s());
console.log(b.s("x"));
console.log(b.s("y", 0));
const c: A = new C();
console.log(c.t());
console.log(c.t(NaN));
const a: A = new A();
console.log(a.t(), a.s());
const all: A[] = [new A(), new B(), new C()];
for (const o of all) {
  console.log(o.t(), o.s());
}
const anyB: any = new B();
anyB.t();
anyB.t(-1.25);
console.log(anyB.s());
const m = b.t.bind(b);
m();
console.log(new B().t.length, new A().t.length, new C().t.length, new B().s.length);
