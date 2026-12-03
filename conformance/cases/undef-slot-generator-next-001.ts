// A bare next() sends undefined into a generator whose yield type is
// pointer-shaped, and an exhausted generator completes with undefined.
class Box {
  v = 7;
}
function* g(): Generator<Box, void, Box> {
  const got = yield new Box();
  console.log(got === undefined, typeof got);
  const got2 = yield new Box();
  console.log(got2 === undefined);
}
const it = g();
console.log(it.next().value.v);
console.log(it.next().done);
const r = it.next();
console.log(r.done, r.value === undefined);
function* h(): Generator<string> {
  yield "a";
}
function* outer(): Generator<string> {
  const c = yield* h();
  console.log(c === undefined, typeof c);
}
for (const s of outer()) console.log(s);
