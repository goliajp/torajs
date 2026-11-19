// Classes on an `extends` cycle: the first one evaluated reads a
// binding not yet initialized, and none of them can ever be defined
// (§15.7.14, §9.1.1.1.6). A class extending one on the cycle, written
// before or after it, cannot be defined either.
function cycle() {
  class A extends B {
    m() {
      return 1;
    }
  }
  class B extends A {
    constructor() {
      super();
    }
  }
  return new A().m();
}
try {
  cycle();
} catch (e) {
  console.log("cycle", (e as Error).name);
}
try {
  class C extends E {}
  class D extends C {}
  class E extends D {}
  console.log("no throw");
} catch (e) {
  console.log("three", (e as Error).name);
}
let r = "none";
try {
  class X extends G {}
  class G extends H {}
  class H extends G {}
  console.log("no throw", typeof X);
} catch (e) {
  r = (e as Error).name;
}
console.log("before", r);
r = "none";
try {
  class J extends K {}
  class K extends J {}
  class Z extends J {}
  console.log("no throw", typeof Z);
} catch (e) {
  r = (e as Error).name;
}
console.log("after", r);
