// A relative import of a file in a package outside node_modules whose
// own package.json has "exports" with a "types" condition: tsc reads the
// declaration beside the file (src/index.d.ts, x: number) and accepts the
// program; the "exports" types (dist/index.d.ts, x: string) are what the
// package's own name would read.
import { f } from "./src/index.js";

console.log(f(1), f(2));
