// a namespace import and a default import, the first reaching a
// top-level await through b's side-effect import: s and d have no
// asynchronous dependency and run in the synchronous pass, b and main
// run once c has settled (§16.2.1.5.3.1, §16.2.1.5.3.4
// AsyncModuleExecutionFulfilled)
import * as ns from "./b.ts";
import d from "./d.ts";
console.log("main body", ns.w, d);
