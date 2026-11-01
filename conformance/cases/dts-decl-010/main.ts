// A "types" condition whose array starts with an invalid target
// ("../bad.d.ts"): tsc passes over it to "./t.d.ts" (x: number), not to
// @types/pkg (x: string), and accepts the program.
import { f } from "pkg";

console.log(f(1));
