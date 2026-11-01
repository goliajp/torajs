// a method called through a Proxy of an object literal runs with the
// proxy as receiver (§10.5.8 [[Get]], then §13.3.6.1 EvaluateCall)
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
const a = mk(7);
const p = new Proxy(a, {});
console.log(p.get(), p.label("|"));
