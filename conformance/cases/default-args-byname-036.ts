// the same receiver shapes with defaults that close over outer names
const ta = "a";
const tb = "b";
const tc = "c";
class A {
  set(k: number, f = () => ta) {
    return k + f();
  }
}
class B {
  set(k: number, f = () => tb) {
    return k + f();
  }
}
class A2 extends A {
  set(k: number, f = () => tc) {
    return k + f();
  }
}
function f(a: A) {
  return a.set(1);
}
function g(x: A | B) {
  return x.set(2);
}
console.log(f(new A()), f(new A2()), g(new A()), g(new B()), g(new A2()));
