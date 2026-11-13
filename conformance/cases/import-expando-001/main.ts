// an object an imported module declares is an ordinary extensible
// object in the importer too: a write of a new field through the
// import adds the property (ECMA-262 §10.1.9 OrdinarySet), whether
// the module exports the binding, exports a literal as default, exports
// a binding as default, or is a JSON module (ParseJSONModule builds the
// object as JSON.parse does)
import { o } from "./lib.ts";
import d from "./lib.ts";
import d3 from "./lib3.ts";
import value from "./v.json" with { type: "json" };
import { seen } from "./other.ts";

o.b = 2;
console.log(o.a, o.b, Object.keys(o).join(","));
d.b = "two";
console.log(d.a, d.b, Object.keys(d).join(","));
d3.b = [3];
console.log(d3.a, d3.b.length, Object.keys(d3).join(","));
value.extra = "x";
value.inner.added = true;
console.log(value.a, value.extra, value.inner.added, Object.isExtensible(value), seen());
console.log(JSON.stringify(value));
