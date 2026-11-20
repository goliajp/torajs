// Each module's import.meta names its own file, the modules keeping
// their places relative to the entry: one in a directory below it, one
// two below, one whose name is not ASCII
import { meta as lib } from "./sub/lib.ts";
import { meta as e } from "./sub/é.ts";
import { meta as x } from "./sub/deep/x.ts";

const m: any = import.meta;
console.log(lib.dirname === m.dirname + "/sub", x.dirname === m.dirname + "/sub/deep");
console.log(lib.filename === lib.dirname + "/lib.ts", x.filename === x.dirname + "/x.ts");
console.log(e.dirname === m.dirname + "/sub", e.filename === e.dirname + "/é.ts");
console.log(m.filename === m.dirname + "/main.ts", m.dirname.startsWith("/"));
console.log(m.url.startsWith("file://"), m.url.endsWith("/main.ts"));
console.log(lib.url.startsWith("file://"), lib.url.endsWith("/sub/lib.ts"));
console.log(x.url.endsWith("/sub/deep/x.ts"), e.url.endsWith("/sub/%C3%A9.ts"));
console.log(m.url !== lib.url, lib.url !== e.url, e.url !== x.url);
for (const v of [m, lib, e, x]) {
  console.log(v.file, v.main, v.dir === v.dirname, v.path === v.filename);
}
