// in the cycle a -> b -> a, b reads a's `x` through a's namespace from
// a closure: an arrow its own initializer calls, and a function a calls
// before and after declaring `x`. Both reads ahead of the declaration
// are in its dead zone (a ReferenceError). b declares a class, so no
// module body waits for the import
const ns: any = await import("./a.ts");
console.log(ns.early, ns.z, ns.late);
