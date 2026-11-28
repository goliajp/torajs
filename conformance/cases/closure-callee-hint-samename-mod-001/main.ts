// the entry's top-level `op` and the library's local `op`
import { user } from "./lib.ts";
function op(n: number, a: (s: string) => string) { return a("v" + n); }
console.log(user(), op(2, (s) => s + "!"));
