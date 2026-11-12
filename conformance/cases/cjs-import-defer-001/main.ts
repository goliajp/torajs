// a deferred namespace of a CommonJS file: the file evaluates at the
// first string-keyed read (§16.2.1.4.1 EvaluateModuleSync), and the
// namespace then holds what its exports hold, as an import of the file
// reads them (the names learnt once its body ran, as Bun has them); a
// symbol key does not evaluate it. Bun evaluates the file before the
// importer, and Node 26 does not parse `import defer`
import defer * as ns from "./c.cjs";
console.log("main body");
console.log(Object.prototype.toString.call(ns));
console.log(Object.keys(ns).join(","), ns.a, "b" in ns, "zz" in ns, ns.default.a);
console.log(Object.isExtensible(ns), Reflect.set(ns, "a", 5), ns.a);
import defer * as again from "./c.cjs";
console.log(again === ns);
