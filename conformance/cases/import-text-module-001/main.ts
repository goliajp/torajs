// `with { type: "text" }` (import-text): the module's one export,
// `default`, is the file's text, UTF-8 decoded — a byte order mark goes
// and a byte that is not UTF-8 reads as U+FFFD. Any file can be read
// this way, a source file included, and that text module is a module of
// its own beside the file's source module.
import poem from "./poem.txt" with { type: "text" };
import * as ns from "./poem.txt" with { type: "text" };
import { again } from "./other";
import bom from "./bom.txt" with { type: "text" };
import empty from "./empty.txt" with { type: "text" };
import bad from "./bad.bin" with { type: "text" };
import libText from "./lib.ts" with { type: "text" };
import { b } from "./lib.ts";

console.log(typeof poem, JSON.stringify(poem));
console.log(Object.getOwnPropertyNames(ns).join(","), ns.default === poem, again === poem);
console.log(bom.length, bom);
console.log(typeof empty, empty.length);
console.log(bad.length, bad.charCodeAt(1).toString(16));
console.log(JSON.stringify(libText), b);
