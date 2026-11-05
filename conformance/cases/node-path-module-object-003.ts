// the module object read as a value: the posix accessor and the default
// export are the object itself
import path, { posix } from "node:path";
import * as ns from "node:path";

console.log(path.posix === path, posix === path);
console.log(ns.default === path);
console.log(ns.default.extname("f.txt"));
console.log(path.posix.join("p", "q"));
