// c1 and c2 both re-export x; importing both runs x's body once
import { log } from "./log.ts";

const a: any = await import("./c1.ts");
log.push("c1");
const b: any = await import("./c2.ts");
console.log(a.v, b.v, "[" + log.join(",") + "]");
