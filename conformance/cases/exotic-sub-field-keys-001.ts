// Own keys of an exotic subclass instance: indices first (Array,
// TypedArray), then the fields in declaration order.
class A extends Array<string> {
  z = 1;
  a = 2;
}
const a = new A("p", "q");
console.log(Object.keys(a).join(","), JSON.stringify(a), a instanceof Array, Array.isArray(a));

class M extends Map<string, number> {
  z = 1;
  a = 2;
}
const m = new M([["k", 1]]);
console.log(Object.keys(m).join(","), JSON.stringify(m), Object.getPrototypeOf(Object.getPrototypeOf(m)) === Map.prototype);

class T extends Uint8Array {
  z = 1;
}
const t = new T(2);
console.log(Object.keys(t).join(","), t.length);

class D extends Date {
  z = 1;
}
const d = new D(0);
console.log(Object.keys(d).join(","), d instanceof Date);
