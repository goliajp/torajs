// `import * as Map` binds a namespace object (§16.2.1.6.2) under the
// builtin's name for this module: a member read is the export, a
// missing member reads undefined (§10.4.6.8), and the builtin is still
// reachable through globalThis.

import * as Map from "./builtin-shadow-call-009-lib.ts";
import * as JSON from "./builtin-shadow-call-009-lib.ts";

console.log(Map.tag, Map.twice(4), typeof Map);
console.log((JSON as any).missing, JSON.tag);
const m = new globalThis.Map([[1, "one"]]);
console.log(m.get(1), globalThis.JSON.stringify({ k: Map.tag }));
