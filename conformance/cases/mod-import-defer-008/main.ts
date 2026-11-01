// an import() of a module an import defer request names evaluates it, and
// the deferred namespace then reads the same evaluation: the body runs once,
// and an evaluation error is the same value both ways
import { log } from "./log.ts";
import defer * as dep from "./dep.ts";
import defer * as outer from "./outer.ts";
import defer * as bad from "./bad.ts";

log.push("main");
const m: any = await import("./dep.ts");
log.push("import " + m.x);
log.push("read " + dep.x);
const leaf: any = await import("./leaf.ts");
log.push("import " + leaf.y);
log.push("read " + outer.z);
console.log(log.join(","));

let first: unknown;
try {
  await import("./bad.ts");
} catch (e) {
  first = e;
}
let second: unknown;
try {
  bad.w;
} catch (e) {
  second = e;
}
console.log((first as any).reason, first === second);
