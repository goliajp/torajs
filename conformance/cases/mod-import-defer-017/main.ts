// an import() written first but run last: a deferred namespace read first
// evaluates the module, and the reflective faces see its bindings set
import { log } from "./log.ts";

function later(): Promise<any> {
  return import("./x.ts");
}

const holder: any = await import("./holder.ts");
log.push("holder");
const a = holder.x.w;
const keys = Object.keys(holder.x).join("|");
const k = "n";
const d: any = Object.getOwnPropertyDescriptor(holder.x, k);
const ns: any = await later();
console.log(a, holder.x[k], d.value, keys, ns.w === a, ns.n);
console.log(log.join(","));
