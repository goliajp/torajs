// a for-in mixin copies an object literal's methods onto another object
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
const src = mk(1);
const dst: any = { _v: 12, _s: "m" };
for (const k in src) {
  dst[k] = src[k];
}
dst._v = 120;
console.log(dst.get(), dst.label("="));
console.log(src.get(), src.label("~"));
