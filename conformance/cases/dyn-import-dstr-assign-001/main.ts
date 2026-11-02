// a module only import() reaches runs its top-level destructuring
// assignments at the import, after the initializers they overwrite
console.log("main");
const ns: any = await import("./m.ts");
console.log("ns", ns.s, ns.n, ns.x, ns.y, ns.z, ns.deep);
console.log("fn", ns.read());
