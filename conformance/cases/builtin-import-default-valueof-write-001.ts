// `valueOf` is inherited and returns the object itself, so a write
// through what it returns is a write to the default export
import fs from "fs";

fs.valueOf().existsSync = (p: string) => false;
console.log(fs.existsSync("/"));
