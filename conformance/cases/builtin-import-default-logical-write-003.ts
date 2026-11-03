// `||=` on one field and `&&=` on another of a built-in module's default
// export: the first keeps the module's function, the second replaces it
import fs from "fs";

fs.existsSync ||= (p: string): boolean => false;
fs.readdirSync &&= (p: string): string[] => ["replaced"];
console.log(fs.existsSync("/"), fs.readdirSync("/"));
