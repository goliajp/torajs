// a method read through a key known only at run time, then called
// through call with another receiver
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
const k = process.argv.length > 99 ? "label" : "get";
const f = a[k];
console.log(f.call({ pad: "p", _s: "c", _v: 11 }, "*"));
console.log(a.get());
