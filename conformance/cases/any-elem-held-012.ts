function go(w: any): void {
  let ys: Map<string, number>[][] = [];
  ys = [[w]];
  try { ys[0].forEach((m: Map<string, number>) => console.log("each", m.size)); console.log("after true"); } catch (e) { console.log("caught", e instanceof TypeError); }
}
go(new Map([["a", 1]]));
go(JSON.parse("5"));
console.log("end");
