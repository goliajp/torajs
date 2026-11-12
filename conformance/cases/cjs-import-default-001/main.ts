// an ES module's import of a CommonJS file: the default import is the
// module's `module.exports` itself, and a namespace import or a named
// import holds what `module.exports` held when the module's body
// finished (Node's "CommonJS Namespaces"), so a later write to the
// exports reaches the default import only. The namespace's keys are
// `default` and the exports' own names, as Bun 1.4 has them; Node 23+
// adds a `"module.exports"` key of its own, which tr does not
import lib from "./lib.cjs";
import * as ns from "./lib.cjs";
import { inc, n } from "./lib.cjs";
import f from "./fn.cjs";
import p from "./prim.cts";
import * as pn from "./prim.cts";
console.log("main body");
console.log(lib.n, n, ns.n, ns.default === lib, typeof ns.inc);
inc();
console.log(lib.n, n, ns.n);
lib.n = 10;
lib.late = 5;
console.log(lib.n, n, ns.n, ns.late, Object.keys(ns).join(","));
console.log(f(), f.extra, p, pn.default, Object.keys(pn).join(","));
