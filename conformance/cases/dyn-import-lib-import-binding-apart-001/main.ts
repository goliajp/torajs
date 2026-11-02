// two import() targets each bind `d` and `v` from a module of their
// own, and both re-export the same `x`
const a = await import("./a.ts");
const b = await import("./b.ts");
console.log(a.va, b.vb, a.x, b.x, a.x === b.x);
