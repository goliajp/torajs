import("./m.ts").then((m: any) => console.log("ok", m.caught, m.o.a, m.s, m.xs.length), (e: any) => console.log("rejected", e && e.constructor && e.constructor.name, e && e.message));
console.log("sync");
