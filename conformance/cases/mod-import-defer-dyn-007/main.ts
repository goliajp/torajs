// a deferred module's initializer with a side effect runs in source order
// with its module body, after the import() target and on first access
import defer * as ns from "./a.ts";

console.log("main start");
const m: any = await import("./b.ts");
console.log("b.g", m.g());
console.log("a.x", ns.x);
console.log("a.x again", ns.x);
