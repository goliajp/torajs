// a CommonJS module reads a binding of an ES module the module graph
// evaluates after it; the bindings' initializers print, once, at the
// require. main.expected is Node 26.13's output
import "./c.cjs";
import { v, w } from "./e.mjs";
console.log("main", v, w);
