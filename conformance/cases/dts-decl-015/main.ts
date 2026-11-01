// A tsconfig.json path maps "lib" to a package directory outside
// node_modules. tsc reads its manifest's "types" (x: number), not the
// stale dist/index.d.ts (x: string) beside the main entry, and accepts
// the program.
import { f } from "lib";

console.log(f(1));
