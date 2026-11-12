// a CommonJS module requires an ES module the module graph evaluates
// after it, and that module imports another one the graph has not
// evaluated yet either (main imports c.cjs, e.mjs, f.mjs; e.mjs imports
// f.mjs): the require evaluates f.mjs, then e.mjs, once each, and
// neither evaluates again at its own place. main.expected is Node
// 26.13's output
import "./c.cjs";
import { v } from "./e.mjs";
import { w, bump } from "./f.mjs";
bump();
console.log("main", v, w);
