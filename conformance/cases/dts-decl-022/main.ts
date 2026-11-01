// helper2.ts, beside this file, imports the package's main entry by
// the path "./node_modules/pkg/index.js", which reads no declaration;
// "pkg" in this file reads types/index.d.ts. tsc without
// noImplicitAny accepts the program.
import type { T } from "pkg";
import { f } from "pkg";
import { h } from "./helper2.ts";

const a: T = f(1);
console.log(a, h());
