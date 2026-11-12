// a deferred module that declares a `var` twice: the binding holds the
// second initializer's value once the module evaluated, at the first
// read of the namespace, also when an importer that is not the entry
// reads it at its own top level
import defer * as ns from "./x.ts";
import { l } from "./l.ts";
console.log("main body", l, ns.a);
