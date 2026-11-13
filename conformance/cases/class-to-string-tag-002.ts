// a `Symbol.toStringTag` key built at run time still gives the class
// its tag for `x.toString()` (§20.1.3.6 step 15): the key reaches the
// class only through a read of `Symbol` the compiler cannot see through
const k = "toString" + "Tag";
const t: symbol = (Symbol as any)[k];
class A {
  get [t](): string {
    return "A";
  }
}
class B extends A {}
class Plain {
  n = 1;
}
console.log(new A().toString(), new B().toString(), new Plain().toString());
const names = Object.getOwnPropertyNames(Symbol).filter((n) => n.startsWith("toStr"));
const u: symbol = (Symbol as any)[names[0]];
class C {
  get [u](): string {
    return "C";
  }
}
console.log(names[0], new C().toString());
