// An "import" condition whose "types" is an absolute path, invalid as
// an "exports" target: tsc passes over it to the next condition,
// "./t.d.ts" (x: number), not to @types/pkg (x: string), and accepts
// the program.
import { f } from "pkg";

console.log(f(1));
