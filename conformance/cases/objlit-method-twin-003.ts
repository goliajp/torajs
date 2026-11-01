// an object literal's method copied by Object.assign runs with the
// target as its receiver (§10.2.1.2 OrdinaryCallBindThis)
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
const target: any = { pad: 0 };
const assigned: any = Object.assign(target, mk(2));
assigned._v = 20;
console.log(assigned.get(), assigned.label(":"));
