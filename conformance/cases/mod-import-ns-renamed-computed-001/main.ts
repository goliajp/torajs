// a namespace object reads an export whose computed initializer landed
// under another spelling, because the entry declares the same name or a
// named import of the module came first
import { c } from "./lib.ts";
import * as ns from "./lib.ts";
const d = 5;
const k = "entry";
console.log(c, d, k, ns.c, ns.d, ns.k);
