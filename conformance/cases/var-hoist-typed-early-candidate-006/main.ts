import("./m.ts").then((m: any) => {
  console.log("before", m.s, m.o, typeof m.s, m["s"], JSON.stringify(Object.keys(m)));
  m.put();
  console.log("after", m.s, JSON.stringify(m.o), m["s"], JSON.stringify(m));
});
