// a dependency of an import() target that program start already
// evaluated is not evaluated again
import { k } from "./c.ts";
import defer * as ns from "./a.ts";

console.log("main start", k);
const m: any = await import("./b.ts");
console.log("b.y", m.y);
console.log("a.x", ns.x);
