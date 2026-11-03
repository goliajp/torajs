// a direct eval writing a field of a built-in module's default export
// (§19.2.1.1: the eval code sees the module's bindings): a later call
// through the object calls the new function
import fs from "fs";

eval("fs.existsSync = (p) => false");
console.log(fs.existsSync("/"));
