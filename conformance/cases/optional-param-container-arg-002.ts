// An optional container parameter handed an empty container: the body
// writes into it and reads back what it wrote, as the declared type.
function fa(x?: number[]): number {
  if (!x) return -1;
  x.push(1.5);
  return x[0] + 1;
}
console.log(fa([]), fa([2]), fa());
function fm(x?: Map<string, number>): number {
  if (!x) return -1;
  x.set("k", 2.5);
  return (x.get("k") as number) + x.size;
}
console.log(fm(new Map()), fm(new Map([["a", 1]])), fm());
