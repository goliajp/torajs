function mk(w: any): [Set<number> | null, Set<number> | null] { return [new Set([1]), w]; }
function go(w: any): void {
  const t = mk(w);
  try { console.log("s", t.map((s: Set<number> | null) => s === null ? -1 : s.size).join(",")); } catch (e) { console.log("caught", e instanceof TypeError); }
}
go(new Set([1, 2]));
go(7);
console.log("end");
