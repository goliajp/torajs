// in the cycle a -> b -> a, b writes and deletes a's `x` through a's
// namespace. Module code is strict: §10.4.6.9 [[Set]] and §10.4.6.10
// [[Delete]] answer false, so each is a TypeError and the binding
// keeps its value
const ns: any = await import("./a.ts");
console.log(ns.out);
