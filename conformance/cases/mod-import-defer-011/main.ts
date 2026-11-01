// two deferred modules with one synchronous dependency in common: whichever
// is read first evaluates the dependency, and the other one reads it
// already evaluated
import { log } from "./log.ts";
import defer * as a from "./a.ts";
import defer * as b from "./b.ts";

log.push("main");
console.log(b.x);
console.log(log.join(","));
console.log(a.x);
console.log(log.join(","));
