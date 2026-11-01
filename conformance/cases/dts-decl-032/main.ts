// A JavaScript module reached first from a JavaScript importer, its
// declaration file read once a TypeScript importer names it: the
// module's class D, whose field initializers it builds a constructor
// for, leaves the entry's own class D and its constructor as written.
import { fromJs } from "./a.js";
import { pair } from "./h.ts";

class B {
  v: number;
  constructor(v: number) {
    this.v = v;
  }
}
class D extends B {
  e: number;
  constructor(v: number) {
    super(v + 1);
    this.e = 6;
  }
}
const d = new D(4);
const p = pair();
console.log(fromJs(), p.left, p.right, d.v, d.e);
