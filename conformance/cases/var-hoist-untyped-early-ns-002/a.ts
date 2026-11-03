// §16.2.1.6.4 — a module only import() reaches: vars without an
// annotation are undefined until their declarations run, read
// through the namespace object b holds over it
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
