// a top-level await that rejects: every import() of the module rejects
// with the same error, and the body runs once
let e1: any = undefined;
let e2: any = undefined;
try {
  await import("./c.ts");
} catch (e) {
  e1 = e;
}
try {
  await import("./c.ts");
} catch (e) {
  e2 = e;
}
console.log(e1 === e2, e1 instanceof TypeError, e1.message);
