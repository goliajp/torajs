// an import() target holding a top-level await: its body runs once the
// import is evaluated, and its namespace resolves after the body ends
Promise.resolve().then(() => console.log("entry job"));
const p: any = import("./c.ts");
console.log("entry sync");
const ns: any = await p;
console.log("ns", ns.before, ns.got, ns.after);
