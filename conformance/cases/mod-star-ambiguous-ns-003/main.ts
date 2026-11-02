// One binding reached through several `export *` paths, or re-exported
// from an import, is not ambiguous: §16.2.1.6.3 compares the resolved
// bindings, not the paths.
import * as s from "./same.ts";

console.log(Object.keys(s).join(), s.x, "x" in s);
