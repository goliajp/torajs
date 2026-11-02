// a class keeps every declaration initializing at program start; the
// destructuring assignments still run with the body, at the import
console.log("main");
const ns: any = await import("./m.ts");
console.log("ns", ns.s, ns.n, ns.k);
console.log("fn", ns.read());
