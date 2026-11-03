// §16.2.1.6.4 — vars without an annotation are undefined from the
// module's instantiation until their declarations run; the namespace
// object b holds over this module reads them on every access
import { peek, later } from "./b.ts";
console.log("a head", peek());
export var arr = [1, 2];
export var o = {};
export var p = { k: 5 };
export var f = () => 1;
console.log("a tail", peek());
arr.push(3);
p = { k: 6 };
f = () => 2;
console.log("a end", peek());
later();
