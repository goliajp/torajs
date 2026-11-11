// `delete super.x` is a ReferenceError (§13.5.1.2 step 4.b) in every
// specialization of a generic method and of a method in a generic body
class A {
  x = 1;
}
class B<T> extends A {
  v: T;
  constructor(v: T) {
    super();
    this.v = v;
  }
  kill(): string {
    try {
      delete super.x;
      return "no throw";
    } catch (e) {
      return (e instanceof ReferenceError) + "";
    }
  }
}
console.log(new B(1).kill());
console.log(new B("s").kill());
function f<T>(v: T): string {
  const o = {
    m() {
      try {
        delete super.x;
        return "no throw";
      } catch (e) {
        return (e instanceof ReferenceError) + "";
      }
    },
  };
  return o.m() + typeof v;
}
console.log(f(1));
console.log(f("s"));
