// §16.2.1.6.4 — a module only import() reaches: its `string` / array /
// object vars are undefined until their declarations run, read
// through the namespace object b holds over it
import { peek, later } from "./b.ts";
console.log("a head", peek());
export var s: string = "hi";
export var arr: number[] = [1, 2];
export var o: { k: number } = { k: 5 };
export var n: number = 7;
console.log("a tail", peek());
s = s + "!";
arr.push(3);
o = { k: 6 };
console.log("a end", peek());
later();
