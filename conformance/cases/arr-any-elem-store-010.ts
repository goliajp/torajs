// an `any` value handed to push, unshift, fill or splice on an array
// of nullable numbers, of arrays, of bigints, of booleans or of a
// union: TypeScript accepts it, and the element keeps the value as given
function src(k: number): any {
  const t: any[] = [null, undefined, "3", { q: 1 }, 5n, [9], 2.5, true];
  return t[k];
}
const a: (number | null)[] = [1.5, null, 3];
a.fill(src(3), 2);
a.splice(0, 1, src(1), src(6));
console.log(a[0], a[1], a[2], typeof a[3], a.length);
a.push(src(2));
a.unshift(src(6));
console.log(a[0], a[5], typeof a[5], a.length);
const b: number[][] = [[1], [2]];
b.fill(src(2), 1);
b.splice(0, 0, src(0));
b.push(src(5));
console.log(b[0], b[1][0], b[2], b[3][0], b.length);
const c: bigint[] = [1n, 2n];
c.fill(src(6), 1);
c.splice(0, 1, src(2));
c.push(src(4));
c.unshift(src(6));
console.log(c[0], c[1], c[2], c[3], typeof c[1], typeof c[2]);
const d: boolean[] = [true];
d.fill(src(2));
d.splice(1, 0, src(0));
d.push(src(7));
console.log(d[0], d[1], d[2], d.length);
const e: (number | string)[] = [1];
e.push(src(3));
e.fill(src(0), 0, 1);
console.log(e[0], typeof e[1], e.length);
