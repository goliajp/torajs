// A class declared in a function body extends a top-level class whose
// own heritage is an expression: the parent is a run-time value, and
// the child inherits the fields of both (§15.7.14).
function mix(): any {
  return class {
    a = 1;
  };
}
class A extends mix() {
  b = 2;
}
function f() {
  class B extends A {
    c = 3;
  }
  const o: any = new B();
  return [o.a, o.b, o.c].join(" ");
}
console.log(f());
