// every import spelling of the module still binds it, and a local
// named `fs` is the program's own value
import fs from "fs";
import * as nfs from "node:fs";
import { readFileSync, writeFileSync, existsSync } from "fs";

const p = "/tmp/torajs-builtin-fs-global-002.txt";
writeFileSync(p, "hello fs");
console.log(readFileSync(p, "utf8"));
console.log(fs.readFileSync(p, "utf8"));
console.log(nfs.readFileSync(p, "utf8"));
console.log(existsSync(p), fs.existsSync(p), nfs.existsSync(p));
console.log(typeof fs, typeof nfs);
fs.unlinkSync(p);
console.log(nfs.existsSync(p));

function local(): string {
  const fs = { readFileSync: (q: string) => "local " + q };
  return fs.readFileSync("x");
}
console.log(local());
