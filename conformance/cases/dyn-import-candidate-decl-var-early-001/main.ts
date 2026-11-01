const p = import("./m.ts");
console.log("after-call");
p.then((m: any) => {
  console.log("ok", m.peek(), m.a, m.u, m.b, m.s, m.f(1), m.arr.length, m.o.k);
}, (e: any) => console.log("rejected", e && e.constructor && e.constructor.name, e && e.message));
