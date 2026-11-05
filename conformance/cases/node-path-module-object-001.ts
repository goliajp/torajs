// calls through the module object, its posix accessor and the names it
// is bound under, next to parameters that shadow the module's functions
import { join, posix } from "node:path";
import path from "node:path";
import * as ns from "node:path";

function under(join: string): string {
  return path.join(join, "x");
}

function viaPosix(dirname: string): string {
  return posix.dirname(dirname);
}

console.log(path.join("a", "b", "../c"));
console.log(join("/a", "./b"));
console.log(under("dir"));
console.log(viaPosix("/a/b/c"));
console.log(path.posix.join("p", "q"));
console.log(path.posix.posix.normalize("/a//b/../c"));
console.log(posix.relative("/a/b", "/a/c/d"));
console.log(ns.basename("/x/y.ts", ".ts"));
const parsed = path.parse("/home/u/f.tar.gz");
console.log(parsed.dir, parsed.name, parsed.ext);
console.log(path.sep, posix.delimiter);
