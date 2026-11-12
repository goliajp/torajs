// the names an ES module imports from a CommonJS file are the own
// properties `module.exports` holds once the module's body finished, as
// Bun reads them: `module.exports = { a, b }` provides both (Node's
// static guess, cjs-module-lexer, finds neither in an object literal of
// values, and refuses the import), and so does a name a nested call
// wrote. A name the exports lack is no key of the namespace object;
// a named import of one fails (cjs-import-named-002)
import { a, b } from "./obj.cjs";
import * as ns from "./obj.cjs";
import { a as again, late } from "./late.cjs";
console.log(a, b, again, late);
console.log(ns.zz, "zz" in ns, "a" in ns, Object.keys(ns).join(","));
