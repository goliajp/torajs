// a library in the shape of npm's path-exists: `access` either way,
// a caught failure read as absence
import { pathExists, pathExistsSync } from "./lib.ts";
import { writeFileSync, unlinkSync } from "fs";

const p = "/tmp/torajs_conf_builtin_fs_access_lib_001.txt";
writeFileSync(p, "x");
console.log(pathExistsSync(p), pathExistsSync(p + ".missing"));
console.log(await pathExists(p), await pathExists(p + ".missing"));
unlinkSync(p);
console.log(pathExistsSync(p), await pathExists(p));
