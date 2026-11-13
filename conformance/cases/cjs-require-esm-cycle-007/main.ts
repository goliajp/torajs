// a CommonJS module requires an ES module holding a top-level await
// that the module graph has already evaluated (main imports e.mjs,
// then c.cjs). main.expected is Node 26.13's output
import { v } from "./e.mjs";
import "./c.cjs";
console.log("main", v);
