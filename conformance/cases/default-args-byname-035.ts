// a receiver typed by a class, with the method name shared by two
// classes and an override: each call takes the called method's own
// literal default
class A {
  set(k: number, v = 5) {
    return k + v;
  }
}
class B {
  set(k: number, v = 7) {
    return k * v;
  }
}
class A2 extends A {
  set(k: number, v = 9) {
    return k - v;
  }
}
function f(a: A) {
  return a.set(1);
}
function g(x: A | B) {
  return x.set(2);
}
console.log(f(new A()), f(new A2()), g(new A()), g(new B()), g(new A2()));
