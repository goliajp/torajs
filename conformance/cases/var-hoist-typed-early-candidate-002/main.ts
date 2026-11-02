const p = import("./m.ts");
console.log("after-call");
p.then((m: any) => {
  m.bump();
  console.log("ok", m.pn(), m.pb(), m.c, m.n, m.b);
});
