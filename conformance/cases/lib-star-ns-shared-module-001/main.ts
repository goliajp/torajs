// one module reached both by its own namespace import and through
// `export *` pours into two other namespaces
import * as s from "./s";
import * as t from "./t";
import { keys, dflt } from "./u";
import * as ns2 from "./l2";
import { n } from "./cnt";
console.log("default" in s, Object.keys(s).join(","), s.x, s.y);
console.log("default" in t, Object.keys(t).join(","), t.x, t.z);
console.log(dflt, keys, typeof ns2.default, s.x === ns2.x);
const d: any = await import("./l2");
const ds: any = await import("./s");
console.log(d === ns2, ds === s, Object.keys(d).join(","), "default" in ds);
console.log(n);
