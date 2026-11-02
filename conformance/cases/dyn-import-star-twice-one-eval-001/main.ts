// c1 and c2 both re-export x; only c2 is imported, and x's body runs
// once, before c2's namespace resolves
import { log } from "./log.ts";

if (log.length > 0) {
  await import("./c1.ts");
}
const ns: any = await import("./c2.ts");
console.log(ns.v, "[" + log.join(",") + "]");
