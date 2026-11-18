// Object and array members of an object literal, replaced through a
// holder the checker sees as `any`, read back through `this` by a
// literal key, an optional chain, a destructuring pattern and an
// own-property walk.
const make = () => ({
  "a-b": { k: 1 },
  0: { k: 2 },
  f: { x: 1 },
  xs: [1],
  idx() {
    return this["a-b"].k + " " + this[0].k;
  },
  opt() {
    return this?.["a-b"]?.k + " " + this?.f?.x;
  },
  des() {
    const { "a-b": a, 0: b, f } = this;
    return a.k + " " + b.k + " " + f.x;
  },
  vals() {
    return Object.values(this).length + " " + JSON.stringify(this);
  },
  arr() {
    return this.xs.length + " " + this.xs[0];
  },
});
const w = make();
w["a-b"] = { z: 0, k: 8 };
w[0] = { y: 0, k: 9 };
w.f = { q: 0, x: 5 };
w.xs = ["s"];
for (const o of [w, make()]) {
  console.log(o.idx(), "|", o.opt(), "|", o.des());
  console.log(o.vals(), "|", o.arr());
}
