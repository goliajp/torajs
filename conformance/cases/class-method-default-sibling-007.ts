class P {
  m(a: number, b = 2, c = 3): string {
    return "P" + arguments.length + ":" + a + ":" + b + ":" + c;
  }
  s(x = "a long default string"): string {
    return "Ps:" + x;
  }
  k(x = 1): string {
    return "Pk:" + x;
  }
  self(): string {
    return this.m(9) + " " + this.k();
  }
}
class Q {
  m(a: number, b = 20, c = 30): string {
    return "Q" + arguments.length + ":" + a + ":" + b + ":" + c;
  }
  s(x = "another long default"): string {
    return "Qs:" + x;
  }
  k(x = "q"): string {
    return "Qk:" + x;
  }
}
class B {
  t(x = 4): number {
    return x;
  }
}
class D extends B {
  t(x = 4): number {
    return x * 10;
  }
}
class O {
  t(x = 7): number {
    return x + 1000;
  }
}
function f(p: P): string {
  return p.m(1, undefined) + " " + p.m(1, undefined, 7) + " " + p.m(1) + " " + p.s();
}
function viaB(b: B): number {
  return b.t();
}
function maybe(p: P | undefined): string | undefined {
  return p?.m(5);
}
console.log(f(new P()));
console.log(viaB(new B()), viaB(new D()), new O().t(1));
console.log(maybe(new P()), maybe(undefined));
console.log(new P().self());
console.log(new Q().m(1), new Q().s(), new Q().k());
