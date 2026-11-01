// an object literal's methods reading `this` run with the receiver the
// call hands them (§10.2.1.2 OrdinaryCallBindThis): an object inheriting
// from a literal some function returned, or the thisArg of `call`
function mk(seed: number) {
  return {
    _v: seed,
    _s: "s" + seed,
    get(): number {
      return this._v;
    },
    twice(k: number) {
      return this.get() * 2 + k;
    },
    label(sep: string) {
      return this._s + sep + this._v;
    },
    count() {
      return arguments.length + this._v;
    },
    self() {
      return this;
    },
    bump() {
      this._v += 1;
      return this._v;
    },
  };
}
const base = mk(3);
console.log(base.get(), base.twice(1), base.label("-"), base.count(1, 2), base.bump());
const c = Object.create(mk(4));
console.log(c.get(), c.twice(1), c.label(":"), c.count(9), c.self() === c);
console.log(c.bump(), Object.getPrototypeOf(c)._v, Object.hasOwn(c, "_v"));
c._s = "own";
console.log(c.label("/"));
console.log(base.get.call({ _v: 40 }), base.label.call({ _v: 1, _s: "x" }, "+"));
const d = Object.create(c);
console.log(d.twice(0), d.label("."));
