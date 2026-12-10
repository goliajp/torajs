function go(w: any): void {
  const xs: (Set<number> | null)[] | null = [new Set([1]), w];
  try {
    console.log("s", xs?.map((s: Set<number> | null) => s === null ? -1 : s.size).join(","));
  } catch (e) {
    console.log("caught", e instanceof TypeError);
  }
}
go(new Set([1, 2]));
go(7);
console.log("end");
