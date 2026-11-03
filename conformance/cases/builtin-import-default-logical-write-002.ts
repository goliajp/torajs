// `??=` on a field of a built-in module's default export that holds a
// function leaves it in place (§13.15.2): the call still reaches the
// module's function
import fs from "fs";

fs.existsSync ??= (p: string): boolean => false;
console.log(fs.existsSync("/"));
