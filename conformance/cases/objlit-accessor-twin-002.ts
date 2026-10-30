// Reflect.get runs an object literal's getter against the receiver it
// is handed (§28.1.6): another object, an array, a primitive
type T = { _v: number; readonly g: number };
const typed: T = {
  _v: 3,
  get g() {
    return this._v + 4;
  },
};
console.log(Reflect.get(typed, "g"));
console.log(Reflect.get(typed, "g", { _v: 10 }));
console.log(Reflect.get(typed, "g", [1, 2]));
console.log(Reflect.get(typed, "g", 5));
console.log(typed.g);

function mk() {
  return {
    _v: 1,
    get g() {
      return this._v;
    },
    get self() {
      return this;
    },
    get kind() {
      return typeof this;
    },
  };
}
const lit = mk();
console.log(Reflect.get(lit, "g", { _v: 42 }));
console.log(Reflect.get(lit, "g", [1, 2]));
console.log(Reflect.get(lit, "g", 5));
console.log(Reflect.get(lit, "g", "str"));
const r = { z: 1 };
console.log(Reflect.get(lit, "self", r) === r, lit.self === lit);
console.log(Reflect.get(lit, "kind", 5), Reflect.get(lit, "kind", "s"), Reflect.get(lit, "kind", true));
const arr = [lit];
console.log(Reflect.get(arr[0], "g", { _v: "from-arr" }));
