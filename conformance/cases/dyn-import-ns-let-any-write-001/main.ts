console.log("main");
const ns: any = await import("./a.ts");
console.log(ns.a, ns.b, ns.c, ns.read());
console.log(ns["a"], JSON.stringify(Object.values(ns).filter((v: any) => typeof v !== "function")));
