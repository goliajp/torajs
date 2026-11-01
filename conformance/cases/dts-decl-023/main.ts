// "pkg/other" is a JavaScript module with no declaration that imports
// the package's main entry by "./index.js". tsc reads no declaration
// for a JavaScript importer, so the main entry keeps what "pkg" reads
// from types/index.d.ts, and tsc without noImplicitAny accepts the
// program.
import type { T } from "pkg";
import { f } from "pkg";
import { g } from "pkg/other";

const a: T = f(1);
console.log(a, g(1));
