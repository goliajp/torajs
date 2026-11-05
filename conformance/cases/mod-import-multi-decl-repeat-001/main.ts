// a destructuring export requested by several import declarations runs
// its initializer and its default once
import { c } from "./lib.ts";
import { d } from "./lib.ts";
import { g } from "./lib.ts";
import * as ns from "./lib.ts";
const e = "entry";
console.log(c, d, g, e);
console.log(ns.c, ns.d, ns.e, ns.g, ns.c === c);
