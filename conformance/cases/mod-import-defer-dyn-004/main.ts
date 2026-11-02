// a deferred namespace read first evaluates the module shared with an
// import() target; the import() then evaluates only the target
import defer * as ns from "./a.ts";

console.log("main start");
console.log("a.x", ns.x);
const m: any = await import("./b.ts");
console.log("b.y", m.y);
