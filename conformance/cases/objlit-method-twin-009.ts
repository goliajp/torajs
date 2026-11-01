// an instance of a function whose prototype was set to an object
// literal inherits the literal's methods (§10.1.13 OrdinaryCreateFromConstructor)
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
function F(this: any) {
  this._v = 90;
}
F.prototype = mk(9);
const o = new (F as any)();
console.log(o.get(), o.label("^"));
