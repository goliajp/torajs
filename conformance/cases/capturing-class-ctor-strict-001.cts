// ES §11.2.2: all parts of a class are strict code. A class declared
// inside a function and reading that function's locals is still strict
// in its constructor: a frozen-object write throws, and a plain call of a
// nested function sees `this` undefined. Base and derived classes, with and
// without a constructor of their own or an explicit "use strict".
const frozen = Object.freeze({ a: 0 });
function tryIt(label, f) {
  try {
    const r = f();
    console.log(label, "no throw", r);
  } catch (e) {
    console.log(label, e instanceof TypeError ? "TypeError" : "other");
  }
}
function inner() { return this === undefined; }
function base() {
  var cap = 3;
  class Cap { constructor(p) { frozen.a = p + cap; } }
  class CapExplicit { constructor(p) { "use strict"; frozen.a = p + cap; } }
  class CapThis {
    constructor(p) {
      const f = function () { return this === undefined; };
      this.r = f() && p + cap > 0;
    }
  }
  class CapField { f = cap; constructor(p) { frozen.a = p + this.f; } }
  class CapFieldNoCtor { f = (frozen.a = cap); }
  class NoCap { constructor(p) { frozen.a = p; } }
  tryIt("base cap", () => new Cap(1));
  tryIt("base cap explicit", () => new CapExplicit(1));
  tryIt("base cap this", () => new CapThis(1).r);
  tryIt("base cap field", () => new CapField(1));
  tryIt("base cap field no ctor", () => new CapFieldNoCtor());
  tryIt("base nocap", () => new NoCap(1));
}
function derived() {
  var cap = 3;
  class P { constructor() { this.k = cap; } }
  class Cap extends P { constructor(p) { super(); frozen.a = p + cap; } }
  class CapExplicit extends P {
    constructor(p) { "use strict"; super(); frozen.a = p + cap; }
  }
  class CapThis extends P {
    constructor(p) {
      super();
      const f = function () { return this === undefined; };
      this.r = f() && p + cap > 0;
    }
  }
  class CapField extends P { f = cap; constructor(p) { super(); frozen.a = p + this.f; } }
  class CapFieldNoCtor extends P { f = (frozen.a = cap); }
  class CapReturn extends P {
    constructor(p) { super(); frozen.a = p + cap; return { o: 1 }; }
  }
  class NoCap extends P { constructor(p) { super(); frozen.a = p; } }
  tryIt("derived cap", () => new Cap(1));
  tryIt("derived cap explicit", () => new CapExplicit(1));
  tryIt("derived cap this", () => new CapThis(1).r);
  tryIt("derived cap field", () => new CapField(1));
  tryIt("derived cap field no ctor", () => new CapFieldNoCtor());
  tryIt("derived cap return", () => new CapReturn(1));
  tryIt("derived nocap", () => new NoCap(1));
}
base();
derived();
console.log("inner sloppy", inner());
