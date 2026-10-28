// A required override of a defaulted object, class instance, array or
// function parameter, entered through the base with the argument left
// out, sees `undefined`, not the base's default.
class P {
  constructor(public v: number) {}
  get(): number {
    return this.v;
  }
}
class A {
  o(p: P = new P(1.5)): string {
    return "A" + p.v;
  }
  l(o: { k: number } = { k: 2 }): string {
    return "A" + o.k;
  }
  a(xs: number[] = [1, 2]): string {
    return "A" + xs.length;
  }
  f(g: (n: number) => number = (n) => n + 1): string {
    return "A" + g(2);
  }
}
class B extends A {
  o(p: P): string {
    return "B" + (p === undefined) + ":" + typeof p + ":" + (p === undefined ? "-" : p.get() + p.v);
  }
  l(o: { k: number }): string {
    return "B" + (o === undefined) + ":" + typeof o + ":" + (o === undefined ? "-" : o.k);
  }
  a(xs: number[]): string {
    return "B" + (xs === undefined) + ":" + typeof xs + ":" + (xs === undefined ? "-" : xs.length);
  }
  f(g: (n: number) => number): string {
    return "B" + (g === undefined) + ":" + typeof g + ":" + (g === undefined ? "-" : g(3));
  }
}
// through the base
const a: A = new B();
console.log(a.o(), a.o(new P(2.5)), a.o(undefined));
console.log(a.l(), a.l({ k: 0.25 }));
console.log(a.a(), a.a([]), a.a([3, NaN]));
console.log(a.f(), a.f((n) => n * 0.5));
// directly on the override, with the value given
const b = new B();
console.log(b.o(new P(0)), b.l({ k: NaN }), b.a([0]), b.f((n) => n - 1.5));
// the base's own rows keep their defaults
const base = new A();
console.log(base.o(), base.l(), base.a(), base.f());
// an array of the base type, and the any lane
const all: A[] = [new A(), new B()];
for (const o of all) console.log(o.o(), o.l({ k: -1 }), o.a());
const anyB: any = new B();
console.log(anyB.o(), anyB.o(new P(4)), anyB.a());
console.log(B.prototype.o.length, A.prototype.o.length);
