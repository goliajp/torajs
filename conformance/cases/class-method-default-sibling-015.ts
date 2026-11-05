// an omitted argument whose parameter is a string-or-number union takes
// the body's own literal default
class A {
  m(k: number | string = "two") {
    return "A:" + k;
  }
}
class B {
  m(k: number | string = 3) {
    return "B:" + k;
  }
}
function f(a: A) {
  return a.m();
}
console.log(f(new A()), f(new B()));
console.log(new A().m(1), new B().m("x"));
