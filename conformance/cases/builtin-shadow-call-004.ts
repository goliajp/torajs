// An imported binding named like a builtin constructor or namespace is
// the module-environment binding (§9.1.1.5) every reference in the
// importing module reaches: a call, a `new`, and a static read off it.

import { String, Number, Map, JSON } from "./builtin-shadow-call-004-lib.ts";

console.log(String(1), Number(2), typeof String);
const m: any = new (Map as any)(3);
console.log(m.v, JSON.parse("x"), JSON.stringify(9));
