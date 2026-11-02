// A generic hierarchy whose rows read argument values: the declared
// parameters hold what the call wrote, short calls included.
class A<T> {
  m(x: T, y?: T) {
    return "A" + arguments.length + ":" + arguments[0] + " x=" + x + " y=" + y;
  }
}
class B<T> extends A<T> {
  m(x: T, y?: T) {
    return "B" + arguments.length + ":" + arguments[0] + " x=" + x + " y=" + y;
  }
}
const a: A<number> = new B<number>();
console.log(a.m(5));
console.log(new A<number>().m(5));
console.log(a.m(5, 6, 7));
console.log(new A<number>().m(8, 9));
const s: A<string> = new B<string>();
console.log(s.m("p"));
console.log(s.m("p", "q", "r"));
