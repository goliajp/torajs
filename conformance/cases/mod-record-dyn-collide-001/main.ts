// a dynamically imported module has its own module environment: its
// reassigned top-level binding and the importer's binding of the same
// name are two separate variables
let count = 5;
const m = await import("./x.ts");
console.log(count, m.get());
