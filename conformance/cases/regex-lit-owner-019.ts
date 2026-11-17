// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: an awaited literal and an async function's returned literal.

async function ag(): Promise<RegExp> {
  const a = await /ab+c/g;
  console.log("awaited", a.source);
  return /ab+c/g;
}

async function aw(n: number): Promise<void> {
  const x = await ag();
  const y1 = new RegExp("ab+d", "g");
  console.log("async", x.source, x.flags, y1.source, n);
}

function f(s: string, n: number): void {
  aw(n);
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
