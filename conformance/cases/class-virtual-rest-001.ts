// An overridden method with a rest parameter, called through the base:
// the arguments are collected once, into the receiver's own rest.
class A {
  sum(...xs: number[]): number {
    let s = 0;
    for (const x of xs) s += x;
    console.log("A", xs.length, s);
    return s;
  }
  tag(head: string, ...rest: string[]): string {
    return "A:" + head + "[" + rest.join("|") + "]";
  }
}
class B extends A {
  sum(...xs: number[]): number {
    console.log("B", xs.length, xs.join(","));
    return xs.length === 0 ? NaN : xs[0];
  }
  tag(head: string, ...rest: string[]): string {
    return "B:" + head + "[" + rest.length + "]";
  }
}
class C extends B {
  sum(...xs: number[]): number {
    console.log("C", xs.map((x) => x * 0.5).join(","));
    return super.sum(...xs);
  }
}
const b: A = new B();
console.log(b.sum());
console.log(b.sum(1.5, 2.25, -0.5));
console.log(b.sum(0, NaN));
console.log(b.tag("h"), b.tag("h", "x", "y"));
const c: A = new C();
console.log(c.sum(3.5, 0));
const xs = [0.25, 4, NaN];
console.log(c.sum(...xs), b.sum(...xs));
const all: A[] = [new A(), new B(), new C()];
for (const o of all) {
  console.log(o.sum(1, 2.5), o.tag("t", "u"));
}
const anyB: any = new B();
console.log(anyB.sum(7.5, 8));
// a defaulted parameter before the rest binds the receiver's own default
class D {
  t(x: number = 1.5, ...ys: number[]): string {
    return "D" + x + ":" + ys.length;
  }
}
class E extends D {
  t(x: number = 2.5, ...ys: number[]): string {
    return "E" + x + ":" + ys.join(",");
  }
}
class F extends D {
  t(x: number, ...ys: number[]): string {
    return "F" + x + ":" + (x === undefined) + ":" + ys.length;
  }
}
const e: D = new E();
const f: D = new F();
console.log(e.t(), e.t(0), e.t(undefined, 3, NaN), e.t(-0.5, 0.25));
console.log(f.t(), f.t(0), f.t(undefined, 3), new D().t());
// a bound method value, and the any lane with a prefix before the rest
const sumOfB = b.sum.bind(b);
console.log(sumOfB(), sumOfB(2.5, 0, -1));
const tagOfC = c.tag.bind(c, "pre");
console.log(tagOfC(), tagOfC("x", "y"));
console.log(anyB.tag("h"), anyB.tag("h", "x", "y"), anyB.tag("h", ...["p", "q", "r"]));
const anyE: any = new E();
console.log(anyE.t(), anyE.t(0.5, 1, 2), anyE.t(undefined, NaN));
