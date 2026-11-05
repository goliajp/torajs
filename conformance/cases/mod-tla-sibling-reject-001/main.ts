// a module whose top-level await rejects after its sibling ran: the
// rejection is the evaluation error of every module waiting for it
// (§16.2.1.5.3.4 AsyncModuleExecutionRejected), so main never runs and
// the error is reported as uncaught
//
// exit-code: 1
import "./a.ts";
import "./b.ts";
console.log("main body");
