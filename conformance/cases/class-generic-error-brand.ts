// An instance of a generic Error subclass is an Error (§20.5.3.4: it is
// built by Error's [[Construct]], so it has [[ErrorData]]), whichever
// specialization of the class builds it.
class GE<T> extends Error {
  v: T;
  constructor(m: string, v: T) {
    super(m);
    this.v = v;
  }
}
const g = new GE<number>("gen", 1);
const h = new GE<string>("str", "x");
console.log(g instanceof Error, String(g), Object.prototype.toString.call(g), g.v);
console.log(h instanceof GE, String(h), Object.prototype.toString.call(h), h.v);
try {
  throw g;
} catch (x) {
  console.log("caught", String(x), Object.prototype.toString.call(x));
}

class E2 extends Error {
  constructor(m: any) {
    super(m);
  }
}
const K: any = E2;
const e = new K("boom");
console.log(e instanceof E2, e instanceof Error, e.message, String(e));
console.log(Object.prototype.toString.call(e));
