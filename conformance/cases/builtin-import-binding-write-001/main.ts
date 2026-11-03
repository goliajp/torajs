// a binding imported from a built-in module is immutable in the
// importer like any other import binding (§16.2.1.5 CreateImportBinding):
// the write is a runtime TypeError, in the entry and in a library alike,
// and the binding keeps the built-in function
import { readFileSync } from "node:fs";
import { still, tryWrite } from "./lib.ts";

const p = "/tmp/torajs_conf_builtin_import_binding_write_001.txt";
console.log(tryWrite(), still(p));
try {
  readFileSync = (q: string) => "";
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError ? "TypeError" : "other");
}
console.log(typeof readFileSync);
