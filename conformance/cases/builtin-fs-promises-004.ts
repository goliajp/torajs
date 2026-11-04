// `fs.promises` is one object whichever binding reaches it: the named
// import, the default export's member, the namespace member and the
// default export of `fs/promises`, imported here before `fs` itself
import fsp from "node:fs/promises";
import fs from "node:fs";
import * as ns from "node:fs";
import { promises } from "node:fs";

console.log(promises === fs.promises, fsp === fs.promises, ns.promises === promises);
const p = "/tmp/torajs_conf_builtin_fs_promises_004.txt";
await promises.writeFile(p, "one");
console.log(await fsp.readFile(p, "utf8"), await fs.promises.readFile(p, "utf8"));
await ns.promises.appendFile(p, " two");
console.log(fs.readFileSync(p, "utf8"), await fsp.exists(p));
await fs.promises.unlink(p);
console.log(fs.existsSync(p), await promises.exists(p));
