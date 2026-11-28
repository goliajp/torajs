// The same map held by a `var`: one binding for the whole generator
// body (§14.3.2), lifted to one field.
const n0 = process.argv.length > 100 ? 9 : 2;
function* g(n: number) {
  var m = [n].map((x) => x + 1);
  yield m[0];
}
for (const v of g(n0)) console.log(v, typeof v);
