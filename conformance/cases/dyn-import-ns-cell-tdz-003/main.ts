// in the cycle a -> b -> a, b evaluates first and its const reads a's
// namespace object before a has run: the object exists and has a's
// exports as keys. b also declares a class, so no module body waits
// for the import
const ns: any = await import("./a.ts");
console.log(ns.x, ns.z, Object.keys(ns).join());
