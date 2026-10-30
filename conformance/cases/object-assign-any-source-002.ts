// Object.assign onto a typed class instance from an `any` source: the
// target's integrity rules hold, a value the field's type cannot hold
// still reads back through the class's own methods.
class P {
  x = 1;
  y = "s";
  sum(): number { return this.x + 1; }
  desc(): string { return typeof this.x + ":" + this.x; }
}
function attempt(label: string, f: () => void): void {
  try { f(); console.log(label, "ok"); }
  catch (e) { console.log(label, e instanceof TypeError ? "TypeError" : "other"); }
}

const frozen = Object.freeze(new P());
const anyX: any = { x: 5 };
attempt("frozen any", () => { Object.assign(frozen, anyX); });
attempt("frozen typed", () => { Object.assign(frozen, { x: 5 }); });
console.log(frozen.x);

const sealed = Object.preventExtensions(new P());
attempt("non-extensible any new key", () => { Object.assign(sealed, { z: 1 } as any); });
attempt("non-extensible any old key", () => { Object.assign(sealed, anyX); });
console.log(sealed.x);

class G {
  #v = 2;
  get v(): number { return this.#v; }
}
const g = new G();
attempt("getter-only any", () => { Object.assign(g, { v: 3 } as any); });
console.log(g.v);

const p = new P();
const str: any = { x: "seven" };
Object.assign(p, str);
console.log(p.desc());

console.log(new P().sum());

// a temp target released whether the copy finishes or a getter throws
const thrower: any = { get x(): number { throw new Error("no"); } };
let caught = 0;
for (let i = 0; i < 3; i++) {
  try { Object.assign(new P(), thrower); } catch (e) { caught++; }
}
console.log("caught", caught, Object.assign(new P(), { x: 9 }).x);
