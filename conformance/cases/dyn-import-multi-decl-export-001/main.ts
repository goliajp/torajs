// an exported multi-name or destructuring declaration in a module
// import() loads gives every binding to the namespace, live
console.log("main");
const ns: any = await import("./m.ts");
console.log("read", ns.a, ns.b, ns.h, ns.i, ns.c, ns.d, ns.r.join("+"), ns.e, ns.g, ns.x);
console.log("before", ns.n, ns.m);
ns.inc();
console.log("after", ns.n, ns.m);
console.log(Object.keys(ns).sort().join(","));
