const p = import("./m.ts");
console.log("after-call");
p.then((m: any) => {
  console.log("ok", m.a, m.b, m.f(2), m.arr.length, m.o.k, m.bump(), m.a, m.peek());
}, (e: any) => console.log("rejected", e && e.constructor && e.constructor.name, e && e.message));
