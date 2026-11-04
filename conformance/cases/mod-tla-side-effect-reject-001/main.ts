// exit-code: 1
// a rejection after the top-level await of a module reached through a
// side-effect import rejects that module's evaluation and every
// importer waiting on it (§16.2.1.5.3.5 AsyncModuleExecutionRejected):
// the importer's body never runs and the error is uncaught
import "./tla.ts";
console.log("main body");
