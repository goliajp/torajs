// A tsconfig.json path maps "@app/util" to the file src/util.js. tsc
// reads a path mapped to a file as a path, beside the file: the
// sibling src/util.d.ts types it (T, f), and tsc accepts the program.
// The nearest package.json above the file is the project's own, which
// tsc does not meet from node_modules; it is not read for the module.
import type { T } from "@app/util";
import { f } from "@app/util";

const a: T = f(1);
console.log(a);
