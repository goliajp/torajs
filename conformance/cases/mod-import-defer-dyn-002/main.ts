// a two-level chain below an import() target evaluates bottom-up once,
// a deferred namespace read before and after the import
import defer * as ns from "./a.ts";

console.log("main start", ns.x);
const m: any = await import("./b.ts");
const again: any = await import("./b.ts");
console.log("b.v", m.v, again === m);
console.log("a.x", ns.x);
