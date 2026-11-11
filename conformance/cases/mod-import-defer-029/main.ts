// a deferred module whose class reads a `const` declared before it: the
// class's static field sees the constant initialized, and the module's
// other statements run at the first read of the namespace
// (§16.2.1.4.1 EvaluateModuleSync); no import() turns the import-time
// switch on. Bun evaluates a deferred module before its importer
import defer * as ns from "./x.ts";
console.log("main body");
console.log(ns.C.v, ns.base, new ns.C().m());
