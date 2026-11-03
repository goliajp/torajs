import { peek } from "./b.ts";
console.log("a head", peek());
const t: (number | string)[] = [1, "x"];
export let a = 0;
export var s: string = "s";
[a, s] = t as any;
console.log("a tail", peek());
