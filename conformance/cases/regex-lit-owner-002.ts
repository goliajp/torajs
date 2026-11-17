// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: string concatenation and a template.

function f(s: string, n: number): void {
  const u = "" + /q(r)s/g;
  const v = `${/q(r)s/g}`;
  const z0 = "q" + "(r)s/g" + n;
  const m = /q(r)s/g.exec(s + "qrs");
  console.log(u, v, z0, m === null ? "-" : m[1]);
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
