// a logical assignment to a field of a built-in module's default export
// (§13.15.2 `&&=`) stores the new function when the field holds one: a
// later call through the object calls what the field holds now
import fs from "fs";

fs.existsSync &&= (p: string): boolean => false;
console.log(fs.existsSync("/"));
