// `export * from` and `export * as ns from` make c and e requested
// modules of b, and §16.2.1.5.3.1 InnerModuleEvaluation evaluates every
// requested module, so both bodies run before b's and main's even
// though main asks for none of their names
import { w } from "./b.ts";
console.log("main body", w);
