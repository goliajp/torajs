// a built-in module's export used as a value is the module's function
// itself: `typeof`, its `name` and `length`, and the same function read
// through the default export
import { existsSync } from "fs";
import fs from "fs";

console.log(typeof existsSync, existsSync.name, existsSync.length);
console.log(typeof fs.readFileSync, fs.readFileSync.name, fs.existsSync === existsSync);
console.log(existsSync("/"));
