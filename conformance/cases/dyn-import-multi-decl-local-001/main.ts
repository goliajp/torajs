// a module only import() reaches keeps its non-exported multi-name and
// destructuring declarations for its exported functions to read
console.log("main");
const ns: any = await import("./m.ts");
console.log("read", ns.read());
ns.bump();
console.log("again", ns.read());
console.log(Object.keys(ns).sort().join(","));
