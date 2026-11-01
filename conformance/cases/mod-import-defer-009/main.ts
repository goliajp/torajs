// import defer of a module with an asynchronous dependency: the importer
// evaluates that dependency (and what it imports) first, and the deferred
// module itself, with its other synchronous dependencies, still waits for
// the first read of its namespace
import { log } from "./log.ts";
import defer * as ns from "./outer.ts";

log.push("main");
console.log(log.join(","));
console.log(ns.x);
console.log(log.join(","));
