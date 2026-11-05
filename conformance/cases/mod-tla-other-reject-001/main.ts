// a and b both await at the top level. a rejects while b never
// settles: AsyncModuleExecutionRejected (§16.2.1.5.3.5) marks main
// evaluated with a's error, so main's evaluation promise rejects with
// it and the host reports it, though b is still running
//
// exit-code: 1
import "./a.ts";
import "./b.ts";
console.log("main body");
