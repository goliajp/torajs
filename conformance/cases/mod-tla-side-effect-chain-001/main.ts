// main imports b for its side effects only, and b imports c the same
// way; c's top-level await holds b, and b holds main
// (§16.2.1.5.3.1 InnerModuleEvaluation: a module with a
// pending asynchronous dependency is itself evaluated asynchronously)
import "./b.ts";
console.log("main body");
