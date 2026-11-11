// A class instance's integer-keyed expandos are own properties and
// enumerate first on every surface, also when the class declares no
// field (the walk has no row to put them in front of) or its first
// row is a private element.
class A {
  constructor() {
    (this as any).b = 1;
    (this as any)["1"] = 2;
    (this as any)["0"] = 3;
  }
}
const a: any = new A();
console.log(Object.keys(a).join("|"), JSON.stringify(a));
console.log(Object.values(a).join("|"));
console.log(Object.entries(a).map(([k, v]) => k + "=" + v).join("|"));

class E {}
const e: any = new E();
e["1"] = 5;
e.z = 6;
console.log(JSON.stringify(e), Object.values(e).join("|"));

class P {
  #h = 1;
  s = "s";
  peek(): number {
    return this.#h;
  }
}
const p: any = new P();
p[7] = "seven";
console.log(Object.keys(p).join("|"), JSON.stringify(p));
console.log(Object.entries(p).map(([k, v]) => k + "=" + v).join("|"));

class D {
  b = 1;
  10 = "ten";
}
const d: any = new D();
d[3] = "three";
d.z = 0;
console.log(Object.keys(d).join("|"), JSON.stringify(d));
console.log(Object.values(d).join("|"));
