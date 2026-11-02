// an import() target whose static dependency holds a top-level await:
// the target's body waits for the dependency's
const ns: any = await import("./c.ts");
console.log("ns", ns.w);
