// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: a literal returned through a finally block.

let fin = 0;
function mk(n: number): RegExp {
  try {
    if (n >= 0) return /ab+c/g;
  } finally {
    fin = fin + 1;
  }
  return /x/;
}

function f(s: string, n: number): void {
  const a = mk(n);
  const y1 = new RegExp("ab+d", "g");
  console.log(a.source, a.flags, y1.source);
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
console.log(fin);
