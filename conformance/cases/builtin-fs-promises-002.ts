// `fs.promises` read off the default export and off the namespace
// object is the default export of `fs/promises`; a call through it is a
// call of that module's function
import fs from "node:fs";
import * as ns from "fs";
import * as fspNs from "fs/promises";

console.log(fs.promises === ns.promises, fs.promises === fspNs.default);
console.log(fs.promises === ns.default.promises);

const p = "/tmp/torajs_conf_builtin_fs_promises_002.txt";
fs.writeFileSync(p, "abc");
fs.promises
  .readFile(p, "utf8")
  .then((s: string) => {
    console.log(s);
    return ns.promises.writeFile(p, "def");
  })
  .then(() => {
    console.log(fs.readFileSync(p, "utf8"));
    const q = fs.promises;
    return q.unlink(p);
  })
  .then(() => console.log(fs.existsSync(p)));
