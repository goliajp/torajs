// Object reached through globalThis makes one object inherit from a
// literal
function mk(seed: number) {
  return {
    _v: seed,
    _s: "s" + seed,
    get(): number {
      return this._v;
    },
    label(sep: string) {
      return this._s + sep + this._v;
    },
  };
}
const c = globalThis.Object.create(mk(17));
c._v = 170;
console.log(c.get(), c.label(","));
