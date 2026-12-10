function go(w: any): void {
  const ys: Map<string, number>[] = [new Map([["b", 2]])];
  const xs: Map<string, number>[][] = [[w], ys];
  try { xs.forEach((row: Map<string, number>[]) => row.forEach((x: Map<string, number>) => console.log("each", x.size))); console.log("after true"); } catch (e) { console.log("caught", e instanceof TypeError); }
}
go(new Map([["a", 1]]));
go(JSON.parse("5"));
console.log("end");
