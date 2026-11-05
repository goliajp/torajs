// the namespace object of `node:path` holds every export, the default
// export and `posix` among them, both the module object
import * as path from "node:path";

console.log(path.sep, path.delimiter, path.join("a", "..", "b"));
console.log(path.posix.sep, path.posix.join("a", "b"), path.default.join("c", "d"));
console.log(path.default === path.posix, path.posix.posix === path.posix);
console.log(path.basename("/x/y.ts", ".ts"), path.dirname("/x/y.ts"), path.extname("/x/y.ts"));
console.log(path.isAbsolute("/x"), path.relative("/a/b", "/a/c"), path.resolve("/a", "b"));
const p = path.parse("/home/u/f.txt");
console.log(p.dir, p.name, p.ext, path.format(p));
