// `(x.s as any)++` whose [[Set]] must throw in a module's strict code:
// a module namespace object's [[Set]] answers false (§10.4.6.9), and so
// does a frozen object's, a literal's or a class instance's
// (§10.1.9.2 OrdinarySetWithOwnDescriptor step 2.a); PutValue then
// throws a TypeError (§6.2.5.6 step 5.e) and the property keeps its
// value.
import * as ns from "./update-asserted-field-006-lib.ts";

try {
  (ns.s as any)++;
  console.log("no throw", ns.s);
} catch (e) {
  console.log(e instanceof TypeError, ns.s, typeof ns.s);
}

const o = Object.freeze({ s: "5" });
try {
  (o.s as any)++;
  console.log("no throw", o.s);
} catch (e) {
  console.log(e instanceof TypeError, o.s, typeof o.s);
}

class C {
  s: string = "4";
}
const f = Object.freeze(new C());
try {
  --(f.s as any);
  console.log("no throw", f.s);
} catch (e) {
  console.log(e instanceof TypeError, f.s, typeof f.s);
}
