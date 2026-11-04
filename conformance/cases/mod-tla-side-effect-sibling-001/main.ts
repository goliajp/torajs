// two side-effect imports, the first suspending at a top-level await:
// the second has no asynchronous dependency, so InnerModuleEvaluation
// (§16.2.1.5.3.1) executes it synchronously in the same pass, before
// the first resumes; only main, which depends on the first, waits
// (spec order: a before, b body, a after, main body)
import "./a.ts";
import "./b.ts";
console.log("main body");
