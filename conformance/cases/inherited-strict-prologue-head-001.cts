// ES §11.2.2: a strict body stays strict when a pass places statements
// at its head: the arguments object's setup, a class's field
// initializers.
const fz = Object.freeze({ x: 0 });
function tryIt(label, f) {
  try {
    f();
    console.log(label, "no throw");
  } catch (e) {
    console.log(label, e.constructor.name);
  }
}
function outer() {
  "use strict";
  function readsArgs(x) {
    fz.x = arguments.length;
  }
  function readsArgsDefault(x = 1) {
    fz.x = arguments.length;
  }
  tryIt("arguments", () => readsArgs(1));
  tryIt("arguments-default", () => readsArgsDefault());
}
outer();
class F {
  f = 7;
  constructor(a) {
    fz.x = a;
  }
}
class G {
  g = 8;
  constructor(a = 1) {
    fz.x = a;
  }
}
class H {
  m(...xs) {
    fz.x = arguments.length + xs.length;
  }
}
tryIt("field-ctor", () => new F(1));
tryIt("field-ctor-default", () => new G());
tryIt("method-arguments-rest", () => new H().m(1));
