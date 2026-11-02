// §16.2.1.6.3 — two `export *` clauses handing on different bindings
// under one name make it ambiguous, and §16.2.1.10 leaves an ambiguous
// name out of the namespace object's [[Exports]].
import * as m from "./a.ts";

const ns: any = m;
console.log(Object.keys(m).join(), "x" in m, ns.x, m.p, m.q);
console.log(JSON.stringify(m), Reflect.has(m, "x"));
