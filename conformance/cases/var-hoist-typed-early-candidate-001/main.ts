const p = import("./m.ts");
console.log("after-call");
p.then((m: any) => console.log("ok", m.px(), m.pf(), m.b, m.arr.length));
