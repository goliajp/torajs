// an import() target holding a top-level await beside a class: the
// class keeps the program-wide switch off, the body still runs
console.log("entry");
const ns: any = await import("./c.ts");
console.log("ns", new ns.K().n());
