// Object reached through another binding still copies the methods of
// an object literal onto another object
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
const O: any = Object;
const t: any = O.assign({ pad: 0 } as any, mk(0));
t._v = 161;
console.log(t.get(), t.label(";"));
