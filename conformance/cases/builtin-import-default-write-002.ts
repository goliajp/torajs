// `Object.assign` onto a built-in module's default export replaces the
// field it names: a later call through the object calls the new function
import fs from "fs";

Object.assign(fs, { existsSync: (p: string): boolean => false });
console.log(fs.existsSync("/"));
