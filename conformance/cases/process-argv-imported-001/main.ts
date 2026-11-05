// an imported module's top level and its functions read the one argv
import { first, args } from "./lib.ts";
console.log(first === process.argv[0], args() === process.argv);
console.log(Array.isArray(args()));
