// A generic hierarchy's method with an optional parameter of the
// class's type variable, called short through the base type: the
// omitted argument binds no type variable, so the call reaches the
// rows specialized for the receiver's type argument.
class A<T> {
  m(x: T, y?: T) {
    return "A x=" + x + " y=" + y;
  }
}
class B<T> extends A<T> {
  m(x: T, y?: T) {
    return "B x=" + x + " y=" + y;
  }
}
const a: A<number> = new B<number>();
console.log(a.m(5));
console.log(a.m(5, 6));
console.log(new A<number>().m(5));
const s: A<string> = new B<string>();
console.log(s.m("p"));
console.log(s.m("p", "q"));
function first<T>(x: T, y?: T) {
  return "first " + x + " " + y;
}
console.log(first(1));
console.log(first("a", "b"));
