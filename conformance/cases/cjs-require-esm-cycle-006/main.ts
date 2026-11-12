// a CommonJS module requires an ES module the module graph evaluates
// after it, and that module is the first to import a built-in module
// (node:events): the require evaluates the built-in module before it.
// main.expected is Node 26.13's output
import "./c.cjs";
import { v } from "./e.mjs";
console.log("main", v);
