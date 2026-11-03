// a computed-key assignment to a field of a built-in module's default
// export replaces it like a dotted one
import fs from "fs";

fs["existsSync"] = (p: string): boolean => false;
console.log(fs.existsSync("/"));
