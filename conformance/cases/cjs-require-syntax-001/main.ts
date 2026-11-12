// a literal require of a CommonJS file that does not parse, or that
// holds an import or export declaration, builds: it throws the
// SyntaxError Node throws where it runs, and only there, so a guard
// around it keeps the program running. An ES module that requires one
// behind `typeof require` builds too, and the guard holds it back:
// `typeof require` there answers "undefined", as in Node (Bun answers
// "function")
import { load } from "./lib.ts";
try {
  require("./ex.cjs");
} catch (e) {
  console.log("ex", e.name, e.message);
}
try {
  require("./im.cjs");
} catch (e) {
  console.log("im", e.name, e.message);
}
try {
  require("./bad.cjs");
} catch (e) {
  console.log("bad", e.name);
}
console.log("lib", load());
const ok = require("./ok.cjs");
console.log("ok", ok.v);
