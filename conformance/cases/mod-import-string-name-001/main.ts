// an import names an export spelled as a string, which it binds with
// `as` (§16.2.2 ImportSpecifier: ModuleExportName `as` ImportedBinding)
import { "a-b" as ab, "☿" as planet, "default-ish" as d } from "./lib.ts";
console.log(ab, planet(), d);
