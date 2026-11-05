// `fs` exports `promises`, the very object `fs/promises` exports as its
// default, under either spelling of the module name
import { promises } from "fs";
import { promises as nodePromises } from "node:fs";
import { existsSync } from "fs";
import fsp from "fs/promises";
import nodeFsp from "node:fs/promises";

console.log(promises === fsp, nodePromises === fsp, nodeFsp === fsp);
console.log(typeof promises, typeof promises.readFile);

const p = "/tmp/torajs_conf_builtin_fs_promises_001.txt";
promises
  .writeFile(p, "hello")
  .then(() => nodePromises.appendFile(p, " world"))
  .then(() => promises.readFile(p, "utf8"))
  .then((s: string) => {
    console.log(s);
    return nodePromises.unlink(p);
  })
  .then(() => console.log(existsSync(p)));
