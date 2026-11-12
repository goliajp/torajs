// a CommonJS module requires an ES module whose graph holds a top-level
// await only behind an import defer (t.mjs): its importer evaluates
// t.mjs (§16.2.1.5.3.2), so the graph is asynchronous and the require
// throws ERR_REQUIRE_ASYNC_MODULE. Node 26.13 has no import defer, so
// main.expected is cjs-require-esm-cycle-010's Node output with t.mjs
// evaluating ahead of e.mjs; Bun 1.4.4 evaluates t.mjs at the require
// and throws a TypeError
import "./c.cjs";
import { v } from "./e.mjs";
console.log("main", v());
