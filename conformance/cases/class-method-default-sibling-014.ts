// an omitted argument whose parameter is a nullable union takes the
// body's own literal default, next to a class whose default is a plain number
class A {
  m(k: number | null = 2) {
    return k === null ? "A:null" : "A:" + (k + 1);
  }
}
class B {
  m(k = 3) {
    return "B:" + (k + 1);
  }
}
function f(a: A) {
  return a.m();
}
function g(a: A) {
  return a.m(undefined);
}
console.log(f(new A()), f(new B()));
console.log(g(new A()), g(new B()));
console.log(new A().m(null), new A().m(5), new B().m(7));
