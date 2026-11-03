// a `declare` field typed narrower than the inherited field it names
// reads the value the parent's slot holds, whatever its type: a binding
// or a parameter of the declared type receives that value as it is
class H {
  x: number | string = "s";
}
class K extends H {
  declare x: number;
}
const n: number = new K().x;
console.log(n, typeof n);
function g(v: number) {
  return typeof v;
}
console.log(g(new K().x));
const k = new K();
console.log(k.x + 1, k.x * 2, typeof k.x);

class M extends H {
  declare x: number;
  m() {
    const v: number = this.x;
    return [v, typeof v, this.x + 1];
  }
  two(): number {
    return this.x;
  }
}
console.log(new M().m().join(","), typeof new M().two());

// a number written through the declaring class reads back as a number
// through the parent
class W extends H {
  declare x: number;
  set(v: number) {
    this.x = v;
    return this.x + 1;
  }
}
const w = new W();
console.log(w.set(4), w.x, typeof w.x);
const asH: H = w;
console.log(asH.x, typeof asH.x);

// nullable and undefined members of the parent's type are kept too
class B {
  y: number | null = null;
  u: number | undefined = undefined;
  s: string | boolean = true;
}
class D extends B {
  declare y: number;
  declare u: number;
  declare s: string;
}
const d = new D();
const y: number = d.y;
const u: number = d.u;
const s: string = d.s;
console.log(y, typeof y, u, typeof u, s, typeof s);
console.log(d.y === null, d.u === undefined, d.s === true);

// a subclass of the declaring class reads the same slot
class E extends K {}
const e = new E();
const en: number = e.x;
console.log(en, typeof en);
