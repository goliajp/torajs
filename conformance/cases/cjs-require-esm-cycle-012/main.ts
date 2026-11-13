// a CommonJS module requires an ES module (e.mjs) that reaches q.mjs
// only through an import defer, and the graph evaluates q.mjs after
// both: q.mjs is linked, so ready (§16.2.1.4.1.2), and the require runs
// e.mjs without it; q.mjs runs at its own place, and e.mjs's deferred
// namespace reads it once it has. Node 26.13 has no import defer, so
// main.expected follows the spec: Node evaluates a required module at
// the require (cjs-require-esm-cycle-002) and import defer leaves q.mjs
// to its place
import "./c.cjs";
import { v, late } from "./e.mjs";
import { w } from "./q.mjs";
console.log("main", v, w, late());
