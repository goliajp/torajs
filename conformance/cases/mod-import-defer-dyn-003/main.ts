// a module both a deferred module and an import() target import runs
// once, at the import() that reaches it first
import defer * as ns from "./a.ts";

console.log("main start");
const m: any = await import("./b.ts");
console.log("b.y", m.y);
console.log("a.x", ns.x);
