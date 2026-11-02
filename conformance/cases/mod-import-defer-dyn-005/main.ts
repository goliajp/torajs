// an import() of a module an import defer namespace also names: its
// dependency evaluates first, and the namespace read then runs nothing
import defer * as ns from "./b.ts";

console.log("main start");
const m: any = await import("./b.ts");
console.log("b.y", m.y);
console.log("ns.y", ns.y);
