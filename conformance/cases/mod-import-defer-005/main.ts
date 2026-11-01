// a module imported both deferred and eagerly evaluates where the eager
// import puts it; the deferred namespace then reads it without a second run
import { log } from "./log.ts";
import defer * as a from "./a.ts";
import "./b.ts";
import "./a.ts";

console.log(log.join(","));
console.log(a.v, log.join(","));
