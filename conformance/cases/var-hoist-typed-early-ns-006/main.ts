console.log("main head");
import("./a.ts").then((m: any) => console.log("main", m.s, String(m.arr), JSON.stringify(m.o)));
