// The ambiguous `export *` name stays out of the namespace object
// whichever way it is reached: an `import()` of the module, and a
// deferred namespace handed on by a module `import()` loads.
const d: any = await import("./a.ts");
console.log(Object.keys(d).join(), "x" in d, d.x, d.p);
const h: any = await import("./holder.ts");
console.log(h.a.p, Object.keys(h.a).join(), "x" in h.a, h.a.x);
