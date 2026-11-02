// §16.2.1.6.4 — a `number` / `boolean` var is undefined from the
// module's instantiation until its declaration runs; the namespace
// object b holds over this module reads it on every access
import { peek } from "./b.ts";
console.log("a head", peek());
export var n: number = 7;
export var flag: boolean = true;
console.log("a tail", peek());
flag = false;
n = n + 1;
console.log("a end", peek());
