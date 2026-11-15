// a typed default of a method of a class declared inside a function
// reads that function's local, not a top-level binding of the same name
const tag = "top";
function outer(v: string) {
  const tag = v;
  class C {
    m(a: string = tag) {
      return a;
    }
  }
  return new C().m() + "," + C.prototype.m() + "," + new C().m("given");
}
console.log(outer("local"));
console.log(tag);
