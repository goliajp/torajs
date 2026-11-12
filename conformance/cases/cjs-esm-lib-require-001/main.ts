// an imported ES module's own `require` calls load CommonJS modules as
// the entry's do: a request resolves against that module's directory,
// the CommonJS module evaluates once whoever requires it first, a
// require(<expr>) there looks its argument up from that directory too,
// and a require of a file that is not there throws MODULE_NOT_FOUND
// where it runs
import { get, pick, tryMissing } from "./sub/lib.ts";
console.log("main", get());
const shared = require("./sub/c.cjs");
console.log("same exports", shared === pick("c"));
console.log("picked", pick("d").name);
console.log("missing", tryMissing());
