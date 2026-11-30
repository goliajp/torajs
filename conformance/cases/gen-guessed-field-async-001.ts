// The local in an async generator, read after an await, inside a
// for await over a promise and a plain value (each stepped value is
// awaited), and inside a try with a finally.
const n0 = process.argv.length > 100 ? 9 : 2;
async function* g(n: number) {
  const m = [n].map((x) => x + 1);
  await null;
  yield m[0];
  yield m.length;
}
async function* h(n: number) {
  const m = [n].map((x) => x + 1);
  for await (const v of [Promise.resolve(1), 5]) {
    yield v + m[0];
  }
}
async function* t(n: number) {
  try {
    const m = [n].map((x) => x + 1);
    await null;
    yield m[0];
  } finally {
    console.log("fin");
  }
}
(async () => {
  for await (const v of g(n0)) console.log(v, typeof v);
  for await (const v of h(n0)) console.log(v, typeof v);
  for await (const v of t(n0)) console.log(v, typeof v);
})();
