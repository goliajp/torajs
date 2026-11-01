// an object literal's method copied by spread runs with the new
// object as its receiver (§10.2.1.2 OrdinaryCallBindThis)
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
const a = mk(1);
const spread = { pre: 0, ...a, _v: 10 };
console.log(spread.get(), spread.label("-"));
console.log(a.get(), a.label("~"));
