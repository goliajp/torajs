// Relative specifiers resolve the way bun probes them: the literal
// file, then each extension appended, then a JavaScript extension
// swapped for its TypeScript source, then `<dir>/index.<ext>`.
import { x } from "./x.js";
import { d, xFromDir } from "./dir";
import { ab } from "./a.b";
import { q } from "./q.js";
import { e } from "./e.mjs";
console.log("x", x);
console.log("dir", d, xFromDir);
console.log("a.b", ab);
console.log("q", q);
console.log("e", e);
console.log("same x", xFromDir === x);
