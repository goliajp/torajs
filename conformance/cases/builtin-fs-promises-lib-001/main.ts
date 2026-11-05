// a library in the shape of npm's path-exists: it imports the default
// export of `node:fs` and its `promises` export side by side
import { pathExists, pathExistsSync, promisesOf } from "./lib.ts";
import { promises } from "fs";
import { writeFileSync, unlinkSync } from "fs";

const p = "/tmp/torajs_conf_builtin_fs_promises_lib_001.txt";
console.log(promisesOf === promises);
writeFileSync(p, "x");
console.log(pathExistsSync(p));
pathExists(p).then((b: boolean) => {
  console.log("async", b);
  unlinkSync(p);
  console.log(pathExistsSync(p));
  return pathExists(p);
}).then((b: boolean) => console.log("async", b));
