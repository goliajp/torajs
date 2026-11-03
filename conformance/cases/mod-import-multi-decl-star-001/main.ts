// the bindings of exported multi-name and destructuring declarations
// pass through `export *`, by name and through a namespace
import { n, m, p, q, more, s, u, w, own, own2, inc } from "./mid.ts";
import * as ns from "./mid.ts";
console.log("named", n, m, p, q, more.join("+"), s, u, w, own, own2);
console.log("ns", ns.n, ns.m, ns.p, ns.q, ns.more.length, ns.s, ns.u, ns.w);
inc();
console.log("live", n, m, ns.n, ns.m);
console.log(Object.keys(ns).sort().join(","));
