// a module object something writes or binds anew still answers with
// what it holds at the call
import path from "node:path";

const alias = path;
console.log(alias.normalize("a/./b"));
path.join = (...parts: string[]): string => parts.join("+");
console.log(path.join("a", "b"));
console.log(path.posix.join("c", "d"));
console.log(alias.join("e", "f"));
console.log(path.normalize("x//y"));
