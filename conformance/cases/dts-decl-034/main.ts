// Rest-parameter JavaScript functions declared with one fixed
// parameter of each primitive face, read by two importers whose alike
// declaration files keep the faces: every call passes as written.
import { lit, opt, und, bool, big } from "pkg";
import { s } from "./sub/s.ts";

console.log(lit("b"), opt(2), und(3), bool(true), big(2n));
console.log(s());
