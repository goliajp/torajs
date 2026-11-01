// a module with top-level await is not deferred: it evaluates with its
// importer, and its own deferred namespace read while it is still
// evaluating (after the await) throws a TypeError
import defer * as dep from "./dep.ts";

console.log("main", dep.status());
console.log(dep.foo);
