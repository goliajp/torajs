// A class that extends a class of the injected Error hierarchy builds
// on the class compiled from source wherever it is written, here in an
// arrow body and as a class expression.
const xs = [1, 2];
const ok = xs.map((n) => {
  class E2 extends TypeError {
    constructor(m: string) {
      super(m);
    }
  }
  const e = new E2("m" + n);
  return e instanceof TypeError && e.message === "m" + n;
});
console.log(ok.join(","));

const R = class extends RangeError {};
const r = new R("r");
console.log(r instanceof RangeError, r.message);
