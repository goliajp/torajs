// Generator locals whose types are read off their initializers, where
// more than one reading is wrong: two generators at once, two locals of
// one generator, and a local whose initializer reads another local, so
// that its type changes only once the first one is retyped. Each value
// is what the initializer builds (§15.5.4 yields it unchanged).
const n0 = process.argv.length > 100 ? 9 : 2;

function* plusOne(n: number) {
  const m = [n].map((x: any) => x + 1);
  yield m[0];
}
function* prefixed(n: number) {
  const s = [n].map((x) => "s" + x);
  yield s[0];
}
for (const v of plusOne(n0)) console.log(v, typeof v);
for (const v of prefixed(n0)) console.log(v, typeof v);

function* twoLocals(n: number) {
  const m = [n, 3].map((x: any) => x + 1);
  const p = m.map((x) => x * 10);
  yield p[0];
  yield p.length + m[1];
}
for (const v of twoLocals(n0)) console.log(v, typeof v);

function* wrapped(n: number) {
  const m = [n, 4].map((x: any) => x + 1);
  const p = m.map((x) => [x]);
  yield p[0];
  yield p.length + m[0];
}
for (const v of wrapped(n0)) console.log(JSON.stringify(v), typeof v);
