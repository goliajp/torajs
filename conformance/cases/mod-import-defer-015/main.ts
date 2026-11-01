// a cycle: the module an import() evaluates reads its own deferred
// namespace, through a module it requests, before its binding is set
import { log } from "./log.ts";

const ns: any = await import("./x.ts");
const y: any = await import("./y.ts");
log.push("after " + y.peek());
console.log(ns.w);
console.log(log.join(","));
