// a TS `declare` field states a type and defines nothing at run time:
// the declared type is only compared with the inherited field's, a read
// goes through the parent's slot, and the instance keeps the value the
// parent's initializer gave it, in the parent's key order
class B {
  x: number | string = 5;
  y = "b";
  w: string | null = null;
}
class D extends B {
  declare x: number;
  z = 1;
  declare w: string | null;
}
const d = new D();
console.log(d.x + 1, d.y, d.z, d.w, Object.keys(d).join(","));
const n: number = d.x;
console.log(n * 2);

class E extends B {
  declare readonly x: number;
  constructor() {
    super();
    console.log("in ctor:", this.x);
  }
  twice(): number {
    return this.x * 2;
  }
}
const e = new E();
console.log(e.twice(), Object.keys(e).join(","));

class F extends D {
  declare x: number;
  constructor(k: number) {
    super();
    this.x = k;
  }
}
const f = new F(9);
console.log(f.x, Object.keys(f).join(","));
const all: B[] = [new B(), d, e, f];
for (const it of all) console.log(typeof it.x, it.x);

// `declare` stays an ordinary name where no member name follows it
class G {
  declare = 3;
  declare2() {
    return this.declare + 1;
  }
}
console.log(new G().declare2());

// the slot is the parent's: a narrower declared type reads back the
// value the parent's initializer stored, of whatever type it has
class H {
  x: number | string = "s";
}
class K extends H {
  declare x: number;
}
const k = new K();
console.log(k.x, typeof k.x, Object.keys(k).join(","));
const hs: H[] = [new H(), k];
for (const it of hs) console.log(it.x, typeof it.x);

// a method of the declaring class calls the declared type's method on
// the value the inherited slot holds
class M {
  x: number | string = 5;
}
class N extends M {
  declare x: number;
  f() {
    return this.x.toFixed(1);
  }
}
console.log(new N().f());
