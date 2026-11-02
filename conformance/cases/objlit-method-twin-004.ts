// an object literal's method read as a value and stored onto another
// object runs with that object as its receiver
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
const other = { pad: true, _s: "o", _v: 30, get: a.get, label: mk(3).label };
console.log(other.get(), other.label("/"));
console.log(a.get(), a.label("~"));
