import("./m.ts").then((m: any) => console.log("ok", m.o.a, m.o.b, m.xs.length, m.ns.length, m.f.name, m.f(3)), (e: any) => console.log("rejected", e && e.constructor && e.constructor.name, e && e.message));
console.log("sync");
