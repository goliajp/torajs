// A tsconfig.json path maps "pkg" to its directory in node_modules.
// tsc reads that directory's manifest "types" (x: number) and not the
// "types" condition of its "exports" (x: string), and accepts the
// program.
import { f } from "pkg";

const a: number = f(1);
console.log(a);
