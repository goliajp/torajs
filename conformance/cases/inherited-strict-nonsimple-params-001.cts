// ES §11.2.2: code inside a class body, or nested in a strict function,
// is strict even when its own parameter list is not simple (defaults,
// rest, destructuring). A frozen-object write throws, a detached `this`
// stays undefined, and `arguments` does not track the parameters.
const frozen = Object.freeze({ a: 0 });
function tryIt(label, f) {
  try {
    f();
    console.log(label, "no throw");
  } catch (e) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other");
  }
}
class C {
  dflt(x = 1) { frozen.a = x; }
  rest(...xs) { frozen.a = xs[0]; }
  destr({ v }) { frozen.a = v; }
  thisDflt(x = 1) { return this === undefined; }
  thisRest(...xs) { return this === undefined; }
  thisDestr({ v }) { return this === undefined; }
  argsDflt(a = 1) { a = 9; return arguments[0]; }
  argsRest(a, ...xs) { a = 9; return arguments[0]; }
  argsDestr(a, { v }) { a = 9; return arguments[0]; }
  static sDflt(x = 1) { frozen.a = x; }
  *gDestr({ v }) { frozen.a = v; yield v; }
}
const c = new C();
tryIt("class dflt", () => c.dflt(1));
tryIt("class rest", () => c.rest(1));
tryIt("class destr", () => c.destr({ v: 1 }));
tryIt("class static dflt", () => C.sDflt(1));
tryIt("class gen destr", () => c.gDestr({ v: 1 }).next());
const td = c.thisDflt;
const tr = c.thisRest;
const tz = c.thisDestr;
console.log("class this", td(1), tr(), tz({ v: 1 }));
console.log("class args", c.argsDflt(5), c.argsRest(5, 6), c.argsDestr(5, { v: 1 }));

function outer() {
  "use strict";
  function fDflt(a = 1) { frozen.a = a; }
  function fRest(...xs) { frozen.a = xs[0]; }
  function fDestr({ v }) { frozen.a = v; }
  const eDflt = function (a = 1) { frozen.a = a; };
  const eDestr = function ([v]) { frozen.a = v; };
  const aDflt = (a = 1) => { frozen.a = a; };
  const aRest = (...xs) => { frozen.a = xs[0]; };
  const aDestr = ({ v }) => { frozen.a = v; };
  const o = {
    mDflt(a = 1) { frozen.a = a; },
    mDestr({ v }) { frozen.a = v; },
  };
  function* gDestr({ v }) { frozen.a = v; yield v; }
  tryIt("fn dflt", () => fDflt(2));
  tryIt("fn rest", () => fRest(2));
  tryIt("fn destr", () => fDestr({ v: 2 }));
  tryIt("fnexpr dflt", () => eDflt(2));
  tryIt("fnexpr destr", () => eDestr([2]));
  tryIt("arrow dflt", () => aDflt(2));
  tryIt("arrow rest", () => aRest(2));
  tryIt("arrow destr", () => aDestr({ v: 2 }));
  tryIt("objmethod dflt", () => o.mDflt(2));
  tryIt("objmethod destr", () => o.mDestr({ v: 2 }));
  tryIt("gen destr", () => gDestr({ v: 2 }).next());
}
outer();

// `this` and `arguments` readers sit in separate strict functions.
function outerThis() {
  "use strict";
  function thisDflt(a = 1) { return this === undefined; }
  function thisDestr({ v }) { return this === undefined; }
  console.log("fn this", thisDflt(1), thisDestr({ v: 1 }));
}
outerThis();
function outerArgs() {
  "use strict";
  function argsDflt(a = 1) { a = 9; return arguments[0]; }
  function argsDestr(a, [v]) { a = 9; return arguments[0]; }
  console.log("fn args", argsDflt(5), argsDestr(5, [1]));
}
outerArgs();

// Control: sloppy functions with the same parameter lists stay sloppy.
function sDflt(a = 1) { frozen.a = a; return typeof this; }
function sDestr({ v }) { "not a directive that matters"; frozen.a = v; return typeof this; }
function* sGen({ v }, w = 2) { "x"; yield typeof this; yield v + w; }
function sArgs(a) { a = 9; return arguments[0]; }
console.log("sloppy", sDflt(1), sDestr({ v: 1 }), [...sGen({ v: 1 })].join(), sArgs(5), frozen.a);
