// a starts its top-level await in the synchronous pass, then b throws
// there: main's evaluation is rejected (§16.2.1.5.3 Evaluate step 9),
// but a's continuation is already a queued job and runs before the
// error is reported
//
// exit-code: 1
import "./a.ts";
import "./b.ts";
