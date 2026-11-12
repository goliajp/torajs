// when an import() of a CommonJS file evaluates it: in a job after the
// import() expression returned (§13.3.10, §16.2.1.5.3), after every
// statically imported module and the importer's own code up to its
// first await; a file a static import already evaluated does not
// evaluate again, and its import() answers the namespace object the
// static namespace import binds (§16.2.1.10, one object per module).
// The static imports evaluate in the module graph's order, as Node
// runs them; Bun 1.4.4 evaluates d.cjs before a.mjs
import "./a.mjs";
import * as s from "./d.cjs";
console.log("main before");
const p = import("./c.cjs");
console.log("main after import()");
const ns: any = await p;
console.log("resolved", ns.x, ns.default.x);
const again: any = await import("./c.cjs");
console.log("again", again === ns);
const d: any = await import("./d.cjs");
console.log("d", d === s, d.y);
