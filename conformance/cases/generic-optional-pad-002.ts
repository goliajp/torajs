// A generic function whose type variable sits only on optional
// parameters, called with none and with some of them omitted.
function f<T>(x?: T, y?: T) {
  return arguments.length + " " + x + " " + y;
}
function g<T>(x: T, y?: T[]) {
  return x + " " + (y === undefined ? "none" : y.length + ":" + y[0]);
}
function h<T>(x?: T, y?: T) {
  return typeof x + " " + typeof y;
}
console.log(f());
console.log(f(1));
console.log(f(1, 2));
console.log(f("a"));
console.log(g(1));
console.log(g(1, [2, 3]));
console.log(g("s"));
console.log(g("s", ["t"]));
console.log(h());
console.log(h(1));
console.log(h(undefined, 2));
class B<T> {
  m(x: T, y?: T[]) {
    return x + " " + arguments.length + " " + (y === undefined ? "none" : y.join("|"));
  }
  k<U>(x: U, y?: Map<string, U>) {
    return x + " " + (y === undefined ? "none" : y.size);
  }
}
const b = new B<number>();
console.log(b.m(1));
console.log(b.m(1, [2, 3]));
console.log(new B<string>().m("a"));
console.log(b.k(true));
console.log(b.k("u", new Map([["a", "b"]])));
