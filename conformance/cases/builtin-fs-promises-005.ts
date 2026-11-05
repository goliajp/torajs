// the binding `fs` gives `fs/promises`'s default export is the module's
// own: a free `promises` in the importer stays unresolvable, `typeof`
// of it is "undefined" and a read throws a ReferenceError
import fs from "node:fs";

const p = fs.promises;
console.log(typeof promises, typeof p.readFile);
try {
  console.log("read", promises === p);
} catch (e: any) {
  console.log(e instanceof ReferenceError);
}
