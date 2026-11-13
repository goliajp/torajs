// a CommonJS module requires an ES module the module graph evaluates
// after it, and that module holds a top-level await (main imports
// c.cjs, then e.mjs): the require throws ERR_REQUIRE_ASYNC_MODULE
// without evaluating e.mjs, which then evaluates at its own place.
// main.expected is Node 26.13's output
import "./c.cjs";
import { v } from "./e.mjs";
console.log("main", v);
