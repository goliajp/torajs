const ks = ["s", "t", "u", "o", "p", "q", "k"];
import("./m.ts").then((m: any) => {
  const show = () => ks.map((x) => JSON.stringify(m[x])).join(" ");
  console.log("main", m.s, m.t, m.u, m.o.n, m.p.n, m.q.n, m.k, show());
  m.put();
  console.log("main", m.s, m.t, m.o.n, m.k, show());
});
