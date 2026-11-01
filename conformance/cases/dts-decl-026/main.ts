// A relative import of a file in a package outside node_modules: tsc
// reads the declaration beside the file (src/index.d.ts) for the type
// and the call, not the "exports" "types" condition the package's own
// name would read, and accepts the program.
import type { Size } from "./lib/src/index.js";
import { size } from "./lib/src/index.js";

const s: Size = size("abcd");
console.log(s.len + 1);
