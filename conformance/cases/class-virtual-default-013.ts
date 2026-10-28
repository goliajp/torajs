// A required boolean override over a defaulted base parameter, called
// through the base, directly, and with false / true passed. For an
// omitted argument only the reads that do not tell `undefined` from
// `true` are printed (`typeof` and `=== undefined` are left out).
function on(): boolean {
  return true;
}

class A {
  m(flag: boolean = true): string {
    return "A " + (flag === false) + " " + (flag ?? true);
  }
  k(flag: boolean = true, n: number = 6): string {
    return "A " + String(flag) + " " + String(n);
  }
  c(flag: boolean = true): string {
    return "A " + String(flag);
  }
  g(flag: boolean = on(), n: number = 6): string {
    return "A " + String(flag) + " " + String(n);
  }
}
class B extends A {
  m(flag: boolean): string {
    return "B " + (flag === false) + " " + (flag ?? true) + " " + (flag !== false);
  }
  full(flag: boolean): string {
    const f: any = flag;
    return this.m(flag) + " | " + typeof f + " " + (f === undefined) + " " + String(f);
  }
  k(flag: boolean, n: number): string {
    return "B " + (flag === false) + " " + (flag ?? true) + " | " + String(n);
  }
  c(flag: boolean = false): string {
    return "B " + String(flag) + " " + (flag === false);
  }
  g(flag: boolean, n: number = 7): string {
    return "B " + (flag === false) + " " + (flag ?? true) + " " + String(n);
  }
}
class C extends B {
  c(flag: boolean): string {
    return "C " + (flag === false) + " " + (flag ?? true) + " " + (flag !== false);
  }
}

const a: A = new B();
console.log(a.m());
console.log(a.m(false));
console.log(a.m(true));
const b = new B();
console.log(b.m(false), b.full(false));
console.log(b.m(true), b.full(true));
console.log(a.k());
console.log(a.k(false));
console.log(a.k(true, 2));
const xs: A[] = [new A(), new B(), new C()];
for (const x of xs) console.log(x.c(), x.c(false), x.c(true));
console.log(a.g());
console.log(a.g(false), a.g(true, 1));
const base: A = new A();
console.log(base.m(), base.k(), base.c(), base.g());
console.log(B.prototype.m.length, C.prototype.c.length, B.prototype.k.length);
