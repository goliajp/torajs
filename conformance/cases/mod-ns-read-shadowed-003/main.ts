// more frames that declare an `x` of their own around a read of the
// export `x` through its namespace: a parameter whose default reads
// it, a class method's parameter, a `var` in a static block, a named
// function expression's own name, and a function whose class has
// computed keys reading it
import * as ns from "./a.ts";

function g7(x = 0, y = ns.x) { return y + x * 0; }
class C {
  m(x: number) { return ns.x + x * 0; }
  static s = 0;
  static {
    var x = 9;
    C.s = ns.x + x * 0;
  }
}
const f = function x() { return ns.x; };
function g9(x: number) {
  class K {
    static ["k" + ns.x] = x;
    ["m" + ns.x]() { return x; }
  }
  return Object.keys(K)[0] + Object.getOwnPropertyNames(K.prototype)[1];
}
console.log(g7(), new C().m(3), C.s, f(), g9(0));
ns.bump();
console.log(g7(), new C().m(3), f(), g9(0));
