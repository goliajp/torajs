// a primitive or nullish receiver through an object literal's accessor:
// reading a property of undefined throws (§13.3.2.1 GetValue on
// undefined), a primitive reads through its wrapper's prototype
function mk() {
  return {
    _v: 2,
    get k() {
      return this._v;
    },
    get str() {
      return String(this);
    },
  };
}
const lit = mk();
try {
  console.log(Reflect.get(lit, "k", undefined));
} catch (e) {
  console.log("threw", e instanceof TypeError);
}
try {
  console.log(Reflect.get(lit, "k", null));
} catch (e) {
  console.log("threw", e instanceof TypeError);
}
console.log(Reflect.get(lit, "k", 5), Reflect.get(lit, "k", "str"));
console.log(Reflect.get(lit, "str", "abcd"), Reflect.get(lit, "str", [1, 2, 3]));
console.log(Reflect.get(lit, "str", 12), Reflect.get(lit, "str", lit));

// class accessors reading `this` take the receiver Reflect hands them
class C {
  _v = 1;
  get g() {
    return this._v + 100;
  }
  set s(v: number) {
    this._v = v;
  }
}
const inst = new C();
console.log(Reflect.get(inst, "g", { _v: 5 }), Reflect.get(inst, "g", lit));
const other = { _v: 0 };
Reflect.set(inst, "s", 9, other);
console.log(other._v, inst._v, inst.g);
