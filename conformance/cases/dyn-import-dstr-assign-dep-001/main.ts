// the static dependency of an import() target runs its destructuring
// assignments, a comma statement and a chain with its own body
console.log("main");
const t: any = await import("./t.ts");
console.log("both", t.both());
