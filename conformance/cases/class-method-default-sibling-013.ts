// a module-scope binding named `undefined` is a value the call writes,
// in a function and a closure alike
let undefined = 7;
class A {
  m(x = 1) {
    return "A" + x;
  }
}
class B {
  m(x = 2) {
    return "B" + x;
  }
}
function f(a: A) {
  return a.m(undefined);
}
function g(a: A) {
  const call = () => a.m(undefined);
  return call();
}
console.log(f(new A()), f(new B()));
console.log(g(new A()), g(new B()));
console.log(new A().m(), new B().m());
