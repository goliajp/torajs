// Each call reads a regex literal at one position, allocates a few
// same-sized objects, then uses the same literal again: a release
// the position must not make would hand that use a reused cell.
// Position: the module body, which never releases its literals.

let g: any = /ab+c/g;
g = 1;
console.log(typeof /ab+c/g, "" + /ab+c/g, isNaN(/ab+c/g as any), g);
console.log(/ab+c/g);
const z1 = new RegExp("ab+d", "g");
const z2 = "zz" + "yy" + g;
const r = /ab+c/g;
console.log(r.source, r.flags, r.lastIndex, r.test("xabbc"), z1.source, z2);
