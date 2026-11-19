// A class whose parent is declared later in the same list throws a
// ReferenceError where it is written, in a function body, a block, a
// static block, an arrow body and a method body (§15.7.14,
// §9.1.1.1.6); a surrounding `catch` takes it.
function f() {
  class B extends A {}
  class A {}
  return new B();
}
try {
  f();
} catch (e) {
  console.log("f", (e as Error).name);
}
{
  try {
    class D extends C {}
    class C {}
    console.log("no throw", typeof D);
  } catch (e) {
    console.log("block", (e as Error).name);
  }
}
class S {
  static {
    try {
      class Y extends X {}
      class X {}
      console.log("no throw", typeof Y);
    } catch (e) {
      console.log("static", (e as Error).name);
    }
  }
}
const g = () => {
  class Q extends P {}
  class P {}
  return typeof Q;
};
try {
  g();
} catch (e) {
  console.log("arrow", (e as Error).name);
}
class M {
  m() {
    class N extends O {}
    class O {}
    return typeof N;
  }
}
try {
  new M().m();
} catch (e) {
  console.log("method", (e as Error).name);
}
console.log("done", typeof S);
