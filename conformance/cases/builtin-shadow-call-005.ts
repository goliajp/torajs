// A module whose exports are named like builtins, read through its
// namespace object (§10.4.6): each `L.<name>` is the module's binding,
// while the bare names in the importing module stay the builtins.

import * as L from "./builtin-shadow-call-004-lib.ts";

console.log(L.String(1), L.Number(2), L.JSON.parse("q"));
const m: any = new (L.Map as any)(4);
console.log(m.v, String(1) + Number("2"), JSON.stringify([3]));
