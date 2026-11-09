// `?.size` reads the accessor the `.` spelling reads, on a Map or a
// Set whether or not its type admits a nullish value
const m = new Map<string, number>([
  ["a", 1],
  ["b", 2],
]);
const s = new Set<number>([1, 2, 3]);
console.log(m?.size, s?.size);
function sizes(x: Map<string, number> | undefined, y: Set<number> | null): string {
  return `${x?.size} ${y?.size}`;
}
console.log(sizes(m, s), sizes(undefined, null));
const maybe: Map<string, number> | undefined = process.argv.length > 100 ? m : undefined;
console.log(maybe?.size, (maybe?.size ?? 0) + 1);
s.add(4);
console.log(s?.size === 4);
