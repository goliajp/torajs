// `path`, `node:path`, `path/posix` and `node:path/posix` name one
// module; its default export and its named exports reach the same
// functions, and `posix` is the module object itself
import path from "node:path";
import { join, sep, delimiter, toNamespacedPath } from "path";
import posixDefault from "node:path/posix";
import { posix } from "path/posix";

console.log(sep, delimiter, path.sep, path.delimiter);
console.log(join("a", "b"), path.join("a", "b"));
console.log(path.posix === path, posix === path, posixDefault === path);
console.log(path.posix.normalize("/x/../y"), posix.basename("/q/r.ts", ".ts"));
console.log(toNamespacedPath("/a/../b"), path.toNamespacedPath("rel"));
const j = path.join;
console.log(j("/u", "v"));
const fns = [path.dirname, path.basename, path.extname];
for (const f of fns) console.log(f("/a/b.c"));
