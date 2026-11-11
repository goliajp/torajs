// The factory's `__this` literal can intern a struct of its own: its
// seeds for `x: number` / `on: boolean` are any-typed, and the binding's
// layout widens the nested `o.k` to a double. The instances built by
// `new Pt(...)`, by the factory's widened clone (an `any` argument) and
// by its all-any twin (`new Q(...)` with an object argument out of
// `any`) are all Pt's own (§10.2.1.3 binds the arguments as passed):
// one class tag, so the private method's brand check, instanceof,
// `.constructor` and the printed class name read the same for each.
class Pt {
  x: number;
  on: boolean;
  o: { k: number };
  #tag: string;
  constructor(x: number, on: boolean, o: { k: number }) {
    this.x = x;
    this.on = on;
    this.o = o;
    this.#tag = this.#mk(x);
  }
  #mk(x: number): string {
    return "t" + x;
  }
  show(): string {
    return this.#tag + "/" + (this.on ? "on" : "off") + "/" + this.o.k;
  }
  static has(v: any): boolean {
    return #tag in v;
  }
}
const half: any = process.argv.length > 99 ? 1 : 2.5;
const p = new Pt(1, true, { k: 2 });
const v: any = process.argv.length > 99 ? 1 : "7";
const c = new Pt(v, false, { k: half });
const Q: any = Pt;
const src: any = JSON.parse('{"k":3}');
const t = new Q(4, 1, src);
for (const e of [p, c, t]) {
  console.log(e.show(), e instanceof Pt, e.constructor === Pt, Pt.has(e), e.constructor.name);
}
console.log(c.x, typeof c.x, t.on, typeof t.on);
console.log(Pt.has({}), Object.getPrototypeOf(t) === Pt.prototype);
