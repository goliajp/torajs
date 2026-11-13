// a library's own top-level `performance` is a binding of that module
// alone (§16.2.1.6): the entry's free `performance` is the global one
import { libNow } from "./lib.ts";
console.log(libNow(), typeof performance, performance.now() >= 0);
console.log(performance.timeOrigin > 1e12, String(performance));
const p = performance;
console.log(p.now() >= 0);
