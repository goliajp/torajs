// A JavaScript module asks for lib.js before any TypeScript module
// does. tsc reads no declaration for the JavaScript importer; the
// TypeScript one after it asks only for a name already imported, and
// still reads lib.d.ts for its type and its call.
import { fromJs } from "./a.js";
import { pair } from "./h.ts";

const p = pair();
console.log(fromJs(), p.left, p.right);
