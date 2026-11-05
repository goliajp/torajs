// every name bound by an exported multi-name or destructuring declaration
// is a live export, each initializer evaluated once in source order
import { a, b, h, i, c, d, r, e, g, x, y0, y1, rest, n, m, inc } from "./lib.ts";
import * as ns from "./lib.ts";
const sum: number = a + b;
console.log("typed", sum, typeof a);
console.log("var", h, i);
console.log("arr", c, d, r.join("+"));
console.log("obj", e, g, x, y0, y1, JSON.stringify(rest));
console.log("before", n, m, ns.n, ns.m);
inc();
inc();
console.log("after", n, m, ns.n, ns.m);
console.log(Object.keys(ns).sort().join(","));
console.log("ns", ns.a, ns.i, ns.d, ns.g, ns.y1, ns.r.length);
