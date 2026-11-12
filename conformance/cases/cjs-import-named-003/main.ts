// an import may name a CommonJS module's export that is a reserved
// word or no identifier at all (§16.2.2 ModuleExportName: an
// IdentifierName or a string), as `exports.delete = ...` writes one
import { delete as d, class as k, "a-b" as ab, "" as empty } from "./c.cjs";
import * as ns from "./c.cjs";
console.log(d, k, ab, empty);
console.log(ns.delete, ns["a-b"], ns[""]);
