// an object whose prototype Object.setPrototypeOf set to a literal runs
// the literal's methods with itself as receiver (§10.1.8.1 OrdinaryGet)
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
const viaProto: any = Object.setPrototypeOf({ _v: 40 }, mk(4));
console.log(viaProto.get(), viaProto.label("."));
