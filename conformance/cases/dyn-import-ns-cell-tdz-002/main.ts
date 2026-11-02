// in the cycle a -> b -> a, b reads a's `x` through a's namespace
// before a has written it (a ReferenceError) and again, through the
// same function, after the write (the value)
import { log } from "./log.ts";

const ns: any = await import("./a.ts");
console.log(log.join(","), ns.after, ns.x);
