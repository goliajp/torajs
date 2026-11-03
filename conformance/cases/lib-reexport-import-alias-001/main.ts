// a local export of an imported binding is an indirect export of the
// source module's binding, under every spelling the importer asks for
import { x as a } from "./l1";
import { x as b } from "./l2";
import z, { q as r, q, w as v } from "./l3";
import * as ns from "./l3";
import { count as k, inc as i } from "./l4";
console.log(a, b);
console.log(z, r, q, v, ns.q, ns.default, ns.w);
i();
i();
console.log(k);
