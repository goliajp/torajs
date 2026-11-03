// an import() target's `export default <expression>` evaluates with the
// module's body, at the import, in source order
import { log } from "./log.ts";

console.log("[" + log.join(",") + "]");
const ns: any = await import("./c.ts");
console.log(ns.default, "[" + log.join(",") + "]");
