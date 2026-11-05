// a class, a let and a const t initializes after its await, each asked
// for by two import declarations: every request reads the binding t
// initialized, once t's evaluation is done
import { K, n, c } from "./t.ts";
import { K as K2 } from "./t.ts";
import { n as n2 } from "./t.ts";
import { c as c2, bump } from "./t.ts";

console.log(K === K2, new K2().v, K2.name);
console.log(n, n2, c, c2);
bump();
console.log(n, n2);
