// A file imported both as text and as a source module is two modules:
// the entry's `t` binds the text module's default, and the source
// module's own top-level `t` is a different binding the entry's must
// not capture or collide with
import t from "./a.ts" with { type: "text" };
import { x, readT } from "./a.ts";

console.log(JSON.stringify(t));
console.log(x, readT());
console.log(t.startsWith("const t = "), t.length > 0);
