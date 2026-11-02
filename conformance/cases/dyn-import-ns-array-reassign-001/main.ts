const ns: any = await import("./a.ts");
console.log(ns.a, ns.xs, ns.ys, ns["xs"].length);
ns.grow();
console.log(ns.xs, ns["xs"].length, JSON.stringify(Object.values(ns).filter((v: any) => typeof v !== "function")));
