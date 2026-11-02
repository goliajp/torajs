// every binding of an exported multi-name or destructuring declaration
// is an export, read by name, under an alias and through a namespace
import { a, b, c, d, e, f, g, bump } from "./lib.ts";
import { a as a2, d as d2 } from "./lib.ts";
import * as ns from "./lib.ts";
console.log("main", a, b, c, d, e, f, g.join("+"));
console.log("alias", a2, d2);
console.log("ns", ns.a, ns.b, ns.c, ns.d, ns.e, ns.f, ns.g.join("+"));
console.log(Object.keys(ns).sort().join(","));
bump();
console.log("live", a, a2, ns.a);
