// Disagreeing defaults next to an unrelated class with a method of the
// same name, setters and static methods, and `length` of the method
// value (a defaulted parameter does not count, §10.2.10).
class C {
  v = 0;
  set s(x: number) {
    this.v = x;
  }
  t(x: number = 6): number {
    return x;
  }
  static st(x: number = 6): number {
    return x;
  }
}
class D extends C {
  set s(x: number) {
    this.v = x * 2;
  }
  t(x: number = 13): number {
    return x + 100;
  }
  static st(x: number = 13): number {
    return x;
  }
}
class Z {
  t(): number {
    return 0;
  }
}
const b: C = new D();
b.s = 4;
console.log(b.v, b.t(), new C().t(), new Z().t(), new D().t(1));
console.log(b.t.length, new C().t.length, new D().t.length);
let K = C;
K = D;
console.log(K.st(), C.st(), D.st());
const ks = [C, D];
for (const k of ks) console.log(k.st(), k.st(2));

// `null` is a value, never a reason to run the default
class N {
  t(x: number | null = 6): number | null {
    return x;
  }
}
class O extends N {
  t(x: number | null = 13): number | null {
    return x;
  }
}
const o: N = new O();
const oa: any = o;
console.log(o.t(), o.t(null), o.t(undefined), new N().t(null), oa.t(null), oa.t());
