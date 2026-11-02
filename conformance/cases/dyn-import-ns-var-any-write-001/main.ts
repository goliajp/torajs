const ns: any = await import("./a.ts");
console.log(ns.s, ns.n, ns.u, ns.xs, ns["s"], typeof ns.s);
console.log(JSON.stringify(Object.values(ns)));
