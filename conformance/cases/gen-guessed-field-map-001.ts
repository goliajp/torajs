// A generator local whose initializer is a map over an array literal of
// a parameter. The field the local lifts to must hold the array the map
// builds: each element is the callback's return (§23.1.3.21), here
// `n + 1`, so the first yield is 3 for n = 2.
const n0 = process.argv.length > 100 ? 9 : 2;
function* g(n: number) {
  const m = [n].map((x) => x + 1);
  yield m[0];
  yield m.length;
  const s = [n, 3].map((x) => x + 1);
  let t = 0;
  for (let i = 0; i < s.length; i++) t += s[i];
  yield t;
  const c = [n, 3].map((x) => x + 1).filter((x) => x > 3);
  yield c[0];
  yield c.length;
}
for (const v of g(n0)) console.log(v, typeof v);
