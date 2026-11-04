// the `fs` namespace object (`import * as fs`): its functions read and
// called through it, passed around as values, and its `promises` and
// `constants` members, the same objects the default export holds
import * as fs from "node:fs";
import fsd from "node:fs";

const p = "/tmp/torajs_conf_builtin_fs_namespace_001.txt";
fs.writeFileSync(p, "hello");
fs.appendFileSync(p, " world");
console.log(fs.readFileSync(p, "utf8"), fs.existsSync(p));
const read = fs.readFileSync;
console.log(typeof read, read(p, "utf8").length);
console.log(fs.promises === fsd.promises, fs.constants === fsd.constants);
console.log(fs.constants.F_OK, fs.constants.R_OK, fs.constants.W_OK, fs.constants.X_OK);
console.log(await fs.promises.readFile(p, "utf8"));
fs.accessSync(p, fs.constants.R_OK);
await fs.promises.access(p);
console.log("access");
fs.unlinkSync(p);
console.log(fs.existsSync(p), await fs.promises.exists(p));
