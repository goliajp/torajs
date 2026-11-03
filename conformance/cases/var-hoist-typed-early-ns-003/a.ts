// §16.2.1.6.4 — a module only import() reaches: a binding the program
// itself names `__nsvar_flag` beside a boolean var `flag` read through
// the namespace object stays the program's own
import { peek } from "./b.ts";
export var __nsvar_flag: number = 41;
console.log("a head", peek(), __nsvar_flag);
export var flag: boolean = true;
__nsvar_flag++;
console.log("a tail", peek(), __nsvar_flag);
