// An object type keyed by names no identifier spells (`"a-b"`, `0`),
// whose fields hold objects of another shape (the values are `any`
// where they were made, cast to the object type). A literal key reads
// the member it names, by name here, as do the optional spelling and
// destructuring by that key. The reads that would raise (a field
// holding a number, layout-escape RFC §8) are left out: bun answers
// them, tr raises a TypeError. Here every read finds an object and the
// answers match bun's, inside and outside a `try`.
type P = { "a-b": { k: number }; 0: { k: number } };
function mko(): { "a-b": any; 0: any } {
  return { "a-b": JSON.parse('{"z":1,"k":8}'), 0: JSON.parse('{"y":2,"k":9}') };
}
const q = mko() as P;
function f(r: P): string {
  return typeof r["a-b"] + " " + r["a-b"].k + " " + r[0].k;
}
function opt(r: P | null): string {
  return typeof r?.["a-b"] + " " + r?.[0]?.k;
}
function d(r: P): string {
  const { "a-b": x, 0: y } = r;
  return typeof x + " " + x.k + " " + y.k;
}
function dp({ "a-b": x }: P): number {
  return x.k;
}
console.log(f(q));
console.log(opt(q), opt(null));
console.log(d(q));
console.log(dp(q));
try {
  console.log(f(q), d(q));
} catch (e) {
  console.log("caught", e instanceof TypeError);
}
for (const { 0: y } of [q, mko() as P]) console.log(y.k);
