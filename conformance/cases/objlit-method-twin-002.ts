// the other paths that hand an object literal's method a receiver of
// another layout (§10.2.1.2 OrdinaryCallBindThis binds it as is): the
// method copied by spread or Object.assign, stored onto another object,
// reached through a prototype set by Object.setPrototypeOf or a
// `__proto__` key, or called through Reflect.apply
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
const assigned: any = Object.assign({ _s: "as" }, mk(2));
assigned._v = 20;
console.log(assigned.get(), assigned.label(":"));
const other = { _v: 30, _s: "o", get: a.get, label: mk(3).label };
console.log(other.get(), other.label("/"));
const viaProto: any = Object.setPrototypeOf({ _v: 40 }, mk(4));
console.log(viaProto.get(), viaProto.label("."));
const lit: any = { __proto__: mk(5), _s: "p" };
console.log(lit.get(), lit.label("+"));
console.log(Reflect.apply(a.label, { _v: 60, _s: "r" }, ["#"]));
console.log(a.get(), a.label("~"));
