// A built-in module's functions are not defined by ECMAScript source
// text the program wrote: they answer the native form (§20.2.3.5
// step 3), beside an imported file's function that answers its text.
import { readFileSync, writeFileSync } from "fs";
import * as fs from "node:fs";
import { here } from "./lib.ts";

console.log(String(readFileSync));
console.log(writeFileSync.toString());
console.log(String(fs.readFileSync));
console.log(String(here));
console.log(typeof readFileSync, here());
