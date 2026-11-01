import("./m.ts").then((m: any) => console.log("ok", m.rep(), m.show()), (e: any) => console.log("rejected", e && e.constructor && e.constructor.name, e && e.message));
console.log("sync");
