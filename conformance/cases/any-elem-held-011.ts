function go(w: any): void {
  const ms: Map<string, number>[] = [new Map([["b", 2]])];
  const xs: (Map<string, number> | undefined)[] = [...ms, w];
  try { xs.forEach((m: Map<string, number> | undefined) => console.log("each", m === undefined ? "u" : m.size)); console.log("after true"); } catch (e) { console.log("caught", e instanceof TypeError); }
}
go(new Map([["a", 1]]));
go(JSON.parse("5"));
console.log("end");
