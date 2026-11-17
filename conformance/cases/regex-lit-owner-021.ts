// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: member and index assignment targets.

function f(s: string, n: number): void {
  const o: any = {};
  o.x = /ab+c/g;
  const xs: any[] = [0];
  xs[0] = /ab+c/g;
  const y1 = new RegExp("ab+d", "g");
  console.log(o.x.source, xs[0].flags, y1.source);
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
