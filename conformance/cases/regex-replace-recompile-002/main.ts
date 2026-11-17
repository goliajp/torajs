// a regexp exported by one module and re-initialised by another: the
// exporting module's replace callback sees the new pattern's groups,
// whether the importer names the method or builds its key
import { re, f } from "./lib.ts";
import { re as re2, g } from "./lib2.ts";

console.log(f("zaz"));
re.compile("b");
console.log(f("zbz"));

console.log(g("zaz"));
const k = ["comp", "ile"].join("");
(re2 as any)[k]("b");
console.log(g("zbz"));
