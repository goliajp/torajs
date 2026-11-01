// two modules import one module's namespace under different spellings:
// both read the one namespace object (§16.2.1.10 GetModuleNamespace)
import * as a from "./m.ts";
import { same, seen } from "./lib.ts";
console.log(a.v, seen, same(a));
