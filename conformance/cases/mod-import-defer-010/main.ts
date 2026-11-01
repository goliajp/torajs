// a deferred module whose dependencies reach a module that is still
// evaluating is not ready for synchronous execution: reading its namespace
// then throws a TypeError, and the same read after that module finished
// evaluates it
import { log } from "./log.ts";
import "./done.ts";
import { later } from "./a.ts";

log.push("main " + later());
console.log(log.join(","));
