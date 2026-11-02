// a method under a numeric key, read off its literal by a numeric index
// and stored onto another object, runs with that object as receiver
function mk(seed: number) {
  return {
    _v: seed,
    0(): number {
      return this._v;
    },
    1(sep: string) {
      return sep + this._v;
    },
  };
}
const a = mk(1);
const o = { pad: "p", _v: 13, f: a[0], h: a[1] };
console.log(o.f(), o.h("!"));
const g: any = a[0];
console.log(g.call({ pad: 2, _v: 14 }));
console.log(a[0](), a[1]("?"));
