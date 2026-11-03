// in the cycle a -> b -> a, b reads a's `x` through a's namespace from
// frames that declare an `x` of their own (a const, a parameter, a
// catch parameter, an arrow parameter, a loop binding): each read is
// a's binding, never the frame's own `x`
const ns: any = await import("./a.ts");
console.log(ns.first);
