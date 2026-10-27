// Overrides whose defaults differ on parameters of every kind of type:
// strings, arrays, class instances, Maps, unions and `| null`, through
// the base, the any lane and with explicit `undefined` and `null`
// (only `undefined` fires a default). An override that leaves the
// parameter optional binds no default, and an override that drops the
// annotation still binds its own.
class K {
  constructor(public n: number) {}
}
class K2 extends K {
  m = 1;
}
class C {
  s(x: string = "c"): string {
    return "C" + x;
  }
  a(x: number[] = [1]): number {
    return x.length;
  }
  k(x: K = new K(1)): number {
    return x.n;
  }
  m(x: Map<string, number> = new Map()): number {
    return x.size;
  }
  u(x: number | string = 1): string {
    return "C" + x;
  }
  n(x: string | null = "c"): string {
    return "C" + x;
  }
  o(x: number = 6): number | undefined {
    return x;
  }
  p(x: number = 6): number {
    return x;
  }
}
class D extends C {
  s(x: string = "d"): string {
    return "D" + x;
  }
  a(x: number[] = [1, 2, 3]): number {
    return x.length * 10;
  }
  k(x: K = new K(2)): number {
    return x.n * 10;
  }
  m(x: Map<string, number> = new Map([["a", 1]])): number {
    return x.size * 10;
  }
  u(x: number | string = "d"): string {
    return "D" + x;
  }
  n(x: string | null = "d"): string {
    return "D" + x;
  }
  o(x?: number): number | undefined {
    return x;
  }
  p(x = 13): number {
    return x;
  }
}
const b: C = new D();
const c: C = new C();
console.log(b.s(), c.s(), b.s("z"), b.s(undefined));
console.log(b.a(), c.a(), b.a([]), b.a([4, 5]));
console.log(b.k(), c.k(), b.k(new K(5)), b.k(new K2(7)));
console.log(b.m(), c.m(), b.m(new Map()));
console.log(b.u(), c.u(), b.u(7), b.u("q"));
console.log(b.n(), c.n(), b.n(null), c.n(null), b.n(undefined));
console.log(b.o(), c.o(), b.o(2), b.o(undefined));
console.log(b.p(), c.p(), b.p(2));
const a: any = b;
console.log(a.s(), a.s(undefined), a.s("w"), a.a(), a.k(), a.u(), a.n(), a.n(null), a.o());
