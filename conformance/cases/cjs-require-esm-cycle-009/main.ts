// a CommonJS module requires an ES module the module graph evaluates
// after it, whose import (lib.mjs, holding a class) the graph evaluated
// before the CommonJS module: the require evaluates e.mjs only.
// main.expected is Node 26.13's output
import { Box } from "./lib.mjs";
import "./c.cjs";
import { v } from "./e.mjs";
console.log("main", v, new Box(4).n);
