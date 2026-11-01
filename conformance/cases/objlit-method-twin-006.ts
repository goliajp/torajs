// an object literal with a __proto__ key (§B.3.1) inherits the methods
// of the literal it names and runs them with itself as receiver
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
const lit: any = { __proto__: mk(5), _s: "p" };
console.log(lit.get(), lit.label("+"));
