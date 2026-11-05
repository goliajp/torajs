// p and q wait for t; once t settles both are gathered and run in
// [[AsyncEvaluationOrder]] (§16.2.1.5.3.4 steps 7-8). p throws while it
// runs: AsyncModuleExecutionRejected marks main evaluated with an
// error, q still runs, and main never does
//
// exit-code: 1
import "./p.ts";
import { qv } from "./q.ts";
console.log("main body", qv);
