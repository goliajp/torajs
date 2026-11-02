// An overridden method that reads only `arguments.length` next to one
// that reads values in another slot, and a row with a default
// parameter: the count is the one the source wrote, the default still
// applies to the missing value.
class A {
  n(x: number) {
    return "A.n " + arguments.length + " x=" + x;
  }
  v(x: number, y: number = 10) {
    return "A.v " + arguments.length + " " + arguments[0] + " " + arguments[1] + " " + arguments[2] + " y=" + y;
  }
}
class B extends A {
  n(x: number) {
    return "B.n " + arguments.length + " x=" + x;
  }
  v(x: number, y: number = 10) {
    return "B.v " + arguments.length + " " + arguments[0] + " " + arguments[1] + " " + arguments[2] + " y=" + y;
  }
}
const as: A[] = [new A(), new B()];
for (const a of as) {
  console.log(a.n(1));
  console.log(a.n(1, 2, 3));
  console.log(a.v(1));
  console.log(a.v(1, 2));
  console.log(a.v(1, 2, 3));
}
const b = new B();
console.log(b.v(5));
console.log(b.v(5, 6, 7));
