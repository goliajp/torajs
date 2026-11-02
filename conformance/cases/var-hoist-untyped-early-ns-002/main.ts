console.log("main head");
import("./a.ts").then((m: any) => console.log("main", String(m.arr), JSON.stringify(m.p), m.f()));
