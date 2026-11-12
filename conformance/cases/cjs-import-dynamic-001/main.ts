// import() of a CommonJS file resolves to the namespace an import of
// the file binds: `default` is its exports object, the other keys what
// the exports held when its body finished; a second import() answers
// the same object
console.log("main body");
const d: any = await import("./c.cjs");
console.log(Object.keys(d).join(","), d.a, d.default.a, d[Symbol.toStringTag]);
const e: any = await import("./c.cjs");
console.log(d === e);
