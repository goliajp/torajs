// `fs.accessSync` / `fs.promises.access`: success is silent, failure is
// an Error carrying the syscall's code, negated errno, syscall name and
// path, its message `<CODE>: <text>, access '<path>'`. Node documents
// `fsPromises.access` as fulfilling with `undefined`; Bun fulfills with
// `null`, so the `resolved` line follows Node, not Bun. The own keys of
// the error print in Bun's order (`code,path,syscall,errno`); Node's is
// `errno,code,syscall,path`.
import fs from "node:fs";
import { accessSync, constants } from "fs";
import { access } from "fs/promises";

const p = "/tmp/torajs_conf_builtin_fs_access_001.txt";
const missing = "/tmp/torajs_conf_builtin_fs_access_001_missing";
fs.writeFileSync(p, "x");

console.log(constants.F_OK, constants.R_OK, constants.W_OK, constants.X_OK);
console.log(fs.constants === constants);
accessSync(p);
fs.accessSync(p, fs.constants.R_OK);
console.log("present");

function show(e: any) {
  console.log(e instanceof Error, e.name, e.message);
  console.log(e.code, e.errno, e.syscall, e.path === missing || e.path.startsWith(p));
  console.log(Object.keys(e).join(","));
}

try {
  fs.accessSync(missing);
  console.log("no throw");
} catch (e: any) {
  show(e);
}
// a path that walks through a regular file
try {
  accessSync(p + "/below", constants.F_OK);
} catch (e: any) {
  console.log(e.code, e.message === "ENOTDIR: not a directory, access '" + p + "/below'");
}
// no execute bit on the file: even a superuser is refused
try {
  accessSync(p, constants.X_OK);
} catch (e: any) {
  console.log(e.code, e.errno);
}
const f = fs.accessSync;
try {
  f(missing);
} catch (e: any) {
  console.log("through a value", e.code);
}

access(p)
  .then((v: void) => {
    console.log("resolved", v);
    return fs.promises.access(missing, constants.R_OK);
  })
  .then(
    () => console.log("no reject"),
    (e: any) => {
      show(e);
      fs.unlinkSync(p);
    },
  );
