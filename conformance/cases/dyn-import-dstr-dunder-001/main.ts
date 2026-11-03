// a destructuring declaration of names the program spells with `__`
// binds them at the module level of a module only import() reaches
console.log("main");
const ns: any = await import("./m.ts");
console.log("sum", ns.sum());
