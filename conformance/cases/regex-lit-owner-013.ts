// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: a tail call's argument.

"use strict";
function g(r: any, k: number): any {
  if (k == 0) return r.source + r.lastIndex;
  const gg: any = g;
  return gg(/ab+c/g, k - 1);
}

function f(s: string, n: number): void {
  console.log(g(/ab+c/g, 3), g(/ab+c/g, 0));
  const z1 = new RegExp("ab+d", "g");
  const z2 = "zz" + "yy" + n;
  const r = /ab+c/g;
  console.log(r.source, r.flags, r.lastIndex, r.test(s), z1.source, z2);
}
for (let i = 0; i < 3; i++) f("xabbc", i);
