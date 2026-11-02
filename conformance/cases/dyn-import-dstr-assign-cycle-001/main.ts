// c and m import each other and only the import() reaches them; each
// module's destructuring assignment runs with its own body, m's first
const c: any = await import("./c.ts");
console.log("c", c.p, c.q, c.h());
