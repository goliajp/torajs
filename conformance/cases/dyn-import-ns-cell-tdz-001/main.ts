// in the cycle a -> b -> a, b's body runs first and reads a's `x`
// through a's namespace before a has written it: a ReferenceError
import { log } from "./log.ts";

const ns: any = await import("./a.ts");
console.log(log.join(","), ns.x, ns.z);
