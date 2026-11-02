// Reflect.apply calls an object literal's method with the receiver it
// is handed (§28.1.1)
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
console.log(Reflect.apply(a.label, { pad: 1, _s: "r", _v: 60 }, ["#"]));
console.log(a.get(), a.label("~"));
