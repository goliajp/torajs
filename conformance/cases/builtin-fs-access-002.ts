// `fs.accessSync` / `fs/promises` `access` on the arguments Node refuses
// and the paths the kernel refuses. A path holding a NUL is a TypeError
// with code ERR_INVALID_ARG_VALUE, its message quoting the path the way
// `util.inspect` does (Bun quotes it as JSON, `"/tmp/x\u0000junk"`; the
// expected lines follow Node). A path past the kernel's limit reaches
// the kernel whole and fails with ENAMETOOLONG from `access` (Bun names
// `open` and leaves `syscall` unset; the expected lines follow Node). A
// mode whose integer part is outside 0..=7 is a RangeError with code
// ERR_OUT_OF_RANGE; only the name and code are printed, the message
// wording differs between Node versions and Bun.
import fs from "fs";
import { access } from "fs/promises";
import { constants, promises } from "fs";

function arg(e: any) {
  console.log(e instanceof Error, e.name, e.code);
}

try {
  fs.accessSync("/tmp/x\0junk");
  console.log("no throw");
} catch (e: any) {
  arg(e);
  console.log(e.message);
}
// a path whose first 4095 bytes alone name "/", which exists
const long = "/".repeat(5000) + "torajs_conf_builtin_fs_access_002";
try {
  fs.accessSync(long);
  console.log("no throw");
} catch (e: any) {
  console.log(e.code, e.syscall, e.path === long, e.message.startsWith("ENAMETOOLONG: name too long, access '//"));
}
// the fraction is dropped before the range check, as Node does (Bun
// refuses 7.9 and -0.9; the expected lines follow Node)
for (const m of [8, -1, 1.5, 7.9, -0.9, NaN, Infinity, 2 ** 32 + 1]) {
  try {
    fs.accessSync("/tmp", m);
    console.log("no throw", m);
  } catch (e: any) {
    arg(e);
  }
}
fs.accessSync("/", 0);
fs.accessSync("/", undefined);
console.log("default mode");
// the path is checked before the mode, as Node does (v26.2.0)
try {
  fs.accessSync("/a\0b", 8);
  console.log("no throw");
} catch (e: any) {
  arg(e);
}
// a read of `fs.promises` / `fs.constants` is the module's own object
const p = fs.promises;
console.log(p === promises, fs.constants === constants, fs.constants.W_OK);

access("/tmp/a\0b")
  .then(
    () => console.log("no reject"),
    (e: any) => {
      arg(e);
      return access("/", 9);
    },
  )
  .then(
    () => console.log("no reject"),
    (e: any) => arg(e),
  );
