// A package module b.js imports the package's main entry back by its
// path, "./index.js". tsc checks no JavaScript, so that import reads no
// declaration; the main entry keeps the types and signatures "pkg"
// reads from types/index.d.ts, and tsc accepts the program.
import type { T } from "pkg";
import { f, g } from "pkg";

const a: T = f(1);
console.log(a, g(1));
