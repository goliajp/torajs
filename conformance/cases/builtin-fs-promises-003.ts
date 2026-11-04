// a promise of `fs/promises` awaited or chained through whatever
// binding reached it: an alias of the module object, a namespace
// object, an `any` parameter, a `.then` off an `any` receiver
import fsp from "node:fs/promises";
import fs, { promises as fsPromises } from "node:fs";
import * as ns from "node:fs/promises";

const p = "/tmp/torajs_conf_builtin_fs_promises_003.txt";
fs.writeFileSync(p, "hello");

const o = fsp;
console.log("alias", await o.readFile(p, "utf8"));
const q = fs.promises;
console.log("member", await q.readFile(p, "utf8"), await q.exists(p));
const r = fsPromises;
console.log("named", await r.readFile(p, "utf8"));
const s = ns;
console.log("namespace", await s.readFile(p, "utf8"));
console.log("namespace dir", (await s.readdir("/tmp")).includes("torajs_conf_builtin_fs_promises_003.txt"));

async function viaAny(x: any) {
  return await x.readFile(p, "utf8");
}
console.log("any", await viaAny(fsp));

const a: any = fsp;
await a
  .readFile(p, "utf8")
  .then((t: any) => console.log("then any", t))
  .then(() => a.exists(p))
  .then((b: any) => console.log("exists any", b))
  .then(() => a.unlink(p))
  .then((v: any) => console.log("unlink any", v));
console.log(fs.existsSync(p));
