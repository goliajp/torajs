console.log("main");
const m: any = await import("./a.ts");
console.log("main", m.a, m.s);
