// in the cycle a -> b -> a, b reads a's `x` through a's namespace from
// frames that declare an `x` of their own: while b's body runs, a's
// `x` is not initialized yet and each read is a ReferenceError; once
// a has run, each read is a's binding
const ns: any = await import("./a.ts");
const nb: any = await import("./b.ts");
console.log(nb.early, ns.first);
