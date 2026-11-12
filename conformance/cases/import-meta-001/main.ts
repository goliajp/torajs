// §13.3.12 ImportMeta: one object per module, the same object at every
// evaluation, a different one in each module; the host gives it `url`,
// `main`, `dir` / `dirname`, `file` and `filename` / `path` from the
// module's file, and the object takes new properties like any other
import { meta, getMeta } from "./lib";

const m: any = import.meta;
function read(): any {
  return import.meta;
}

console.log(typeof m, m === read(), m === import.meta, Object.getPrototypeOf(m) === null);
console.log(meta === getMeta(), meta === m);
console.log(m.main, meta.main);
console.log(m.file, meta.file);
console.log(m.url === "file://" + m.path, m.filename === m.path);
console.log(m.dir === m.dirname, m.dir + "/" + m.file === m.path);
console.log(m.dirname.endsWith("/import-meta-001"), meta.dirname === m.dirname);
console.log(meta.path.endsWith("/import-meta-001/lib.ts"));
m.added = 1;
console.log(read().added, getMeta().added);
console.log(typeof import.meta.url, typeof import.meta.main);
