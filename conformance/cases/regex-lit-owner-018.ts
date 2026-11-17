// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: a yielded literal.

function* gen(): Generator<RegExp> {
  yield /ab+c/g;
  yield /ab+c/g;
}

function f(s: string, n: number): void {
  for (const x of gen()) console.log(x.source);
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
