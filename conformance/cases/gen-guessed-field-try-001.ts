// A local declared inside a try whose body yields; the finally runs when
// the loop drains the generator.
const n0 = process.argv.length > 100 ? 9 : 2;
function* g(n: number) {
  try {
    const m = [n].map((x) => x + 1);
    yield m[0];
    yield m.length;
  } finally {
    console.log("fin");
  }
}
for (const v of g(n0)) console.log(v, typeof v);
