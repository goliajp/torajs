// Reflect.set runs an object literal's setter with the receiver as
// `this` (§28.1.13): the write lands on the receiver, the literal keeps
// its own value
function mk() {
  return {
    _v: 3,
    set s(v: number) {
      this._v = v * 2;
    },
    get g() {
      return this._v;
    },
  };
}
const lit = mk();
const k = { _v: 0, w: 1 };
console.log(Reflect.set(lit, "s", 4, k));
console.log(k._v, k.w, lit._v, lit.g);

class Box {
  _v = 5;
  label = "box";
}
const b = new Box();
Reflect.set(lit, "s", 6, b);
console.log(b._v, b.label, lit._v);

const d: any = {};
Reflect.set(lit, "s", 7, d);
console.log(d._v, Object.keys(d).join(","));
console.log(Reflect.get(lit, "g", d), Reflect.get(lit, "g", b));

// a setter on a literal read through `this` of the receiver's own
// accessor-free chain
const child = Object.create(lit);
Reflect.set(lit, "s", 8, child);
console.log(child._v, lit._v, Object.prototype.hasOwnProperty.call(child, "_v"));
