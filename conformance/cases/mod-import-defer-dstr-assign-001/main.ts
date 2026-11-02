// a deferred module's destructuring assignments run with its body, at
// the first read of the deferred namespace
import { log } from "./log.ts";
import defer * as a from "./a.ts";

log.push("main");
console.log(log.join(","));
console.log(a.s, a.k, a.read());
console.log(log.join(","));
