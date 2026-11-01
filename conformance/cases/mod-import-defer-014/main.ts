// an import() evaluates a module first; a function and a descriptor read
// through its deferred namespace see the binding it initialized
import { log } from "./log.ts";

const ns: any = await import("./x.ts");
log.push("import " + ns.w);
const holder: any = await import("./holder.ts");
const d: any = Object.getOwnPropertyDescriptor(holder.x, "w");
console.log(holder.x.getW(), d.value, d.writable, Object.keys(holder.x).join("|"));
console.log(ns.getW(), holder.x.w === ns.w);
console.log(log.join(","));
