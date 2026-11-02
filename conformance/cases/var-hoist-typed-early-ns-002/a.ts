// §16.2.1.6.4 — a module only import() reaches: its `number` /
// `boolean` vars are undefined until their declarations run, read
// through the namespace object b holds over it
import { peek } from "./b.ts";
console.log("a head", peek());
export var n: number = 7;
export var flag: boolean = true;
console.log("a tail", peek());
