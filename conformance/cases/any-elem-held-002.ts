function go(w: any): void {
  const t: [Date | null, Date | null] = [new Date(1), w];
  try {
    console.log("t", t.map((d: Date | null) => d === null ? -1 : d.getTime()).join(","));
  } catch (e) {
    console.log("caught", e instanceof TypeError);
  }
}
go(new Date(2));
go("x");
console.log("end");
