// a method under a Symbol key read off its literal and called with
// another receiver
const s = Symbol("m");
function mk(seed: number) {
  return {
    _v: seed,
    [s](): number {
      return this._v;
    },
  };
}
const a = mk(1);
const g = a[s];
console.log(g.call({ pad: "p", _v: 15 }));
console.log(a[s]());
