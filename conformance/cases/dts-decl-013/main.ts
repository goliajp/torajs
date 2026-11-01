// Two specifiers of one module written in one directory: tsc reads
// @types/pkg/index.d.ts (x: number) for "pkg" here and
// @types/pkg/dist/index.d.ts (x: string) for "pkg/dist/index.js" in
// ./c, and accepts both calls. The second specifier is recorded only
// once ./c is walked, after the module was first read for this
// directory.
import { f } from "pkg";
import { h } from "./c";

console.log(f(1), h());
