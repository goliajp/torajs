// where a `Symbol.toStringTag` can come from for `x.toString()`
// (§20.1.3.6 step 15): an object literal's getter, a property defined
// on the class's prototype, and a subclass's getter on a value typed as
// its parent
console.log(
  {
    get [Symbol.toStringTag](): string {
      return "T";
    },
  }.toString(),
);
class D {
  n = 1;
}
Object.defineProperty(D.prototype, Symbol.toStringTag, { value: "D" });
console.log(new D().toString());
class Base {
  n = 1;
}
class Leaf extends Base {
  get [Symbol.toStringTag](): string {
    return "Leaf";
  }
}
const b: Base = new Leaf();
console.log(b.toString(), new Base().toString());
const read = (x: any): any => x[Symbol.toStringTag];
console.log(read(new Leaf()), read(new Base()));
