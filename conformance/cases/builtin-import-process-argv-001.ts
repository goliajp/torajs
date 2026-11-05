// the argv a named import of node:process binds is process.argv
import { argv } from "node:process";
import * as ns from "node:process";
console.log(Array.isArray(argv), argv === process.argv, argv === ns.argv);
console.log(argv.length >= 1, typeof argv[0]);
