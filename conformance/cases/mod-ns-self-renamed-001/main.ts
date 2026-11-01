// the dependency imports its own namespace under the spelling the
// entry also binds, so the resolver moves the dependency's binding
import * as ns from "./dep.ts";
console.log(ns.x, typeof ns);
