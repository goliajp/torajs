// the order module bodies run in across ES modules and CommonJS
// modules, each body printing when it starts:
// - ES module imports CommonJS (a.cjs): the CommonJS module evaluates
//   where the module graph puts it, after first.ts and before l.ts
//   (§16.2.1.5.3.1 InnerModuleEvaluation with the CommonJS module as a
//   leaf, as Node evaluates it);
// - CommonJS requires ES module (a.cjs, e.mjs): e.mjs evaluates at the
//   require, inside a.cjs's body;
// - CommonJS requires CommonJS (b.cjs, c2.cjs): at the require;
// - an ES module's own require (l.ts, b.cjs): where l.ts's body runs.
// Bun 1.4 evaluates every CommonJS module an import names before any
// ES module body (to read its names), printing a.cjs and e.mjs before
// first.ts; this file's main.expected holds Node's order
import { f1 } from "./first.ts";
import { a } from "./a.cjs";
import { l } from "./l.ts";
console.log("main body", f1, a, l);
