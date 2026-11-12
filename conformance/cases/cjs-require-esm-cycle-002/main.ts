// a CommonJS module requires an ES module that the module graph
// evaluates after it (main imports c.cjs, then e.mjs): the require
// evaluates e.mjs there, and e.mjs does not evaluate again at its own
// place (Node's "Loading ECMAScript modules using require()": only a
// module whose evaluation is under way throws ERR_REQUIRE_CYCLE_MODULE).
// main.expected is Node 26.13's output; Bun 1.4.4 prints the same
import "./c.cjs";
import { v } from "./e.mjs";
console.log("main", v);
