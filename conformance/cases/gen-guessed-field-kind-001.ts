// Locals whose initializer builds another kind of array than a number
// array: strings from a map, and the lengths of nested arrays.
const n0 = process.argv.length > 100 ? 9 : 2;
function* g(n: number) {
  const m = [n].map((x) => "s" + x);
  yield m[0];
  const mm = [[n]];
  yield mm[0][0];
  const q = mm.map((r) => r.length);
  yield q[0];
}
for (const v of g(n0)) console.log(v, typeof v);
