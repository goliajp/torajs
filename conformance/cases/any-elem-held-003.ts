function go(w: any): void {
  const xs: (Map<string, number> | undefined)[] = [w];
  try {
    xs.forEach((m: Map<string, number> | undefined) => console.log("each", m === undefined ? "u" : m.size));
    console.log("after true");
  } catch (e) {
    console.log("caught", e instanceof TypeError);
  }
}
go(new Map([["a", 1]]));
go(JSON.parse("5"));
console.log("end");
