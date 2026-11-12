// An instance built through a class value (`const Q: any = Pt; new
// Q(...)`, the factory's all-any twin) is the class's own instance:
// one class tag, so instanceof, the prototype, `.constructor`, the
// Error brand and the printed class name read the same as for `new
// Pt(...)`. Number, string, boolean and object arguments reach typed
// fields and a typed private method as they are (§10.2.1.3 binds an
// argument as passed; §10.1.9.2 stores it as passed).
class Pt {
  x: number;
  s: string;
  b: boolean;
  o: { k: number };
  #tag: string;
  constructor(x: number, s: string, b: boolean, o: { k: number }) {
    this.x = x;
    this.s = s;
    this.b = b;
    this.o = o;
    this.#tag = this.#mk(s, x);
  }
  #mk(s: string, x: number): string {
    return s.toUpperCase() + ":" + (x + 1);
  }
  show(): string {
    return this.#tag + "/" + this.s.length + "/" + (this.b ? "yes" : "no") + "/" + this.o.k;
  }
}
const Q = Pt;
const a = new Q(41, "hi", true, { k: 7 });
console.log(a.show(), a.x + 1, a instanceof Pt, a.constructor === Pt);
const y: any = new Q(1, "abc", 0, { k: 2 });
const w: any = new Q("2", "q", 1, { k: 3 });
console.log(y.show(), y.x * 2, y.s.length, y instanceof Pt, y.constructor === Pt);
console.log(Object.getPrototypeOf(y) === Pt.prototype, y.constructor.name);
console.log(y);
console.log(w.show(), w.x * 2, w.s, w instanceof Pt, w.constructor === Pt, w);
const d = new Pt(5, "zz", true, { k: 9 });
console.log(d, d.show());

class E extends Error {
  code: number;
  constructor(m: string, code: number) {
    super(m);
    this.code = code;
  }
}
const K: any = E;
const e = new K("boom", "7");
console.log(e instanceof E, e instanceof Error, e.message, e.code, typeof e.code);
console.log(Object.prototype.toString.call(e), e.constructor === E);
try {
  throw e;
} catch (x) {
  console.log((x as any).message, x instanceof E);
}
