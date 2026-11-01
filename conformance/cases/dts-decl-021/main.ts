// sub/helper.ts imports the package's main entry by a relative path,
// "../node_modules/pkg/index.js", which reads no declaration beside the
// file: tsc gives that importer the module untyped (an error only
// under noImplicitAny). "pkg" here still reads types/index.d.ts, and
// tsc without noImplicitAny accepts the program.
import type { T } from "pkg";
import { f } from "pkg";
import { h } from "./sub/helper.ts";

const a: T = f(1);
console.log(a, h());
