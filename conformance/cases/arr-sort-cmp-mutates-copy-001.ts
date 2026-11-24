// The sorts that already work on a copy: toSorted, a typed array's
// sort, and an any array with an accessor index whose comparator pops.
const src: number[] = [5, 3, 8, 1];
let done = false;
const out = src.toSorted((x: number, y: number): number => {
  if (!done) { done = true; src.pop(); src.push(100); }
  return x - y;
});
console.log("toSorted", JSON.stringify(out), JSON.stringify(src));

const ta = new Float64Array([5, 3, 8, 1]);
done = false;
ta.sort((x: number, y: number): number => {
  if (!done) { done = true; ta[0] = 42; }
  return x - y;
});
console.log("typed", Array.from(ta).join(","));

const ex: any = [4, 2, 9, 1];
Object.defineProperty(ex, 0, { get() { return 4; }, set(v) { Object.defineProperty(ex, 0, { value: v, writable: true, enumerable: true, configurable: true }); }, configurable: true, enumerable: true });
done = false;
ex.sort((x: number, y: number) => {
  if (!done) { done = true; ex.pop(); }
  return x - y;
});
console.log("accessor", ex.length, JSON.stringify(ex));
