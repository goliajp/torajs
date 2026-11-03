// a built-in module's function is an ordinary function: `new` on it
// constructs an object, so a `new` is a read that keeps the function
import { existsSync } from "fs";

const made = new (existsSync as any)("/");
console.log(typeof made, made === undefined);
