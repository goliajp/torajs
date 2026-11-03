// a library that imports from a built-in module calls, re-exports and
// hands out the imported functions like any other import binding: a
// built-in module is a module record whose exports are functions
import { drop, present, read, readFile, save } from "./lib.ts";
import * as fs from "fs";
import nodefs from "node:fs";

const p = "/tmp/torajs_conf_builtin_import_lib_001.txt";
save(p, "hello");
console.log(present(p));
const r = read;
console.log(r(p, "utf8"));
const g = fs.existsSync;
console.log(g(p), typeof g);
console.log(nodefs.readFileSync(p, "utf8"));
console.log(fs.readFileSync === read, nodefs.existsSync === g);
readFile(p, "utf8").then((s: string) => {
  console.log("async", s);
  drop(p);
  console.log(present(p));
});
