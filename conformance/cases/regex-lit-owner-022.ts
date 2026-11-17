// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: a class field initialiser.

class C {
  re: RegExp = /ab+c/g;
}

function f(s: string, n: number): void {
  const c = new C();
  const d = new C();
  const y1 = new RegExp("ab+d", "g");
  console.log(c.re.source, d.re.flags, y1.source);
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
