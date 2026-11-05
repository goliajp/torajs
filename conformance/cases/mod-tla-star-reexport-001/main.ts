// `export * from` makes c a requested module of b, and §16.2.1.5.3.1
// InnerModuleEvaluation walks every [[RequestedModules]] entry, so c
// evaluates, its top-level await included, before b and main, even
// though main asks for none of c's names
import { w } from "./b.ts";
console.log("main body", w);
