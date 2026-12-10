function mk(w: any): (Map<string, number> | undefined)[] { return [w]; }
function go(w: any): void {
  const xs = mk(w);
  try { xs.forEach((m: Map<string, number> | undefined) => console.log("each", m === undefined ? "u" : m.size)); console.log("after true"); } catch (e) { console.log("caught", e instanceof TypeError); }
}
go(new Map([["a", 1]]));
go(JSON.parse("5"));
console.log("end");
