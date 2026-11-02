// an import() target's static dependency evaluates before the target,
// with an import defer namespace in the same program
import defer * as ns from "./a.ts";

console.log("main start");
const m: any = await import("./b.ts");
console.log("b.g", m.g());
console.log("a.x", ns.x);
