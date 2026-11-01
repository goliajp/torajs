// a deferred namespace read first evaluates a module an import() names
// later: that import finds it evaluated, its bindings initialized
import { log } from "./log.ts";

const holder: any = await import("./holder.ts");
log.push("holder");
const a = holder.x.w;
const b = holder.x.k;
const ns: any = await import("./x.ts");
console.log(a, b, ns.w, ns.k, ns.w === a);
console.log(log.join(","));
