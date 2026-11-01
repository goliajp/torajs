// Only baseUrl is set: "src/util" names src/util.js under it. tsc
// reads such a specifier as a path, beside the file: the sibling
// src/util.d.ts types it (T, f), and tsc accepts the program.
import type { T } from "src/util";
import { f } from "src/util";

const a: T = f(1);
console.log(a);
