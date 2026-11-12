// a CommonJS module requires, twice, an ES module the module graph
// evaluates after it, and that module throws (main imports c.cjs, then
// e.mjs): the first require evaluates e.mjs and throws its error, the
// second throws the same error without evaluating it again, and its
// own place throws that error once more instead of evaluating it, so
// main never runs. main.expected is Node 26.13's output
//
// exit-code: 1
import "./c.cjs";
import { v } from "./e.mjs";
console.log("main", v);
