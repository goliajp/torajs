// §16.2.1.6.2 GetExportedNames: `export *` never hands on `default`,
// also when the module it pours from is imported directly as well or
// is the entry itself; a module's own default stays its own
// (§16.2.1.6.3), and a name two stars bind differently is ambiguous
// and left out (§16.2.1.10)
import * as ns2 from "./l2";
import * as ns3 from "./l3";
import * as a from "./a";
import * as b from "./b";
import * as e from "./e";
export const own = 1;
export default "main";
console.log(ns2.default, ns3.default, Object.keys(ns2).join(","), Object.keys(ns3).join(","));
console.log(a.default, Object.keys(a).join(","), a.x, a.v);
console.log("default" in b, Object.keys(b).join(","), b.v, b.w);
console.log("default" in e, Object.keys(e).join(","), e.own);
const da: any = await import("./a");
const db: any = await import("./b");
console.log(da.default, "default" in db, "x" in db);
