// an import() target over an asynchronous module and an independent
// synchronous one, a second target sharing a module that waits, and
// targets whose asynchronous dependency rejects
const a: any = await import("./a.ts");
console.log("a", a.v);
const b: any = await import("./b.ts");
console.log("b", b.v);
try {
  await import("./r.ts");
} catch (e) {
  console.log("r", (e as any).message);
}
try {
  await import("./r2.ts");
} catch (e) {
  console.log("r2", (e as any).message);
}
