// Object literals with an `any` field pushed and unshifted into an
// array of an object type with a nested object field: each element is
// the literal as written, so `b` holds the number or the very object
// the `any` value was. The reads of a `b` holding a number that tr
// refuses are in layout-escape-struct-slot-020.
type P = { b: { k: number } };
const n: any = 5;
const x: any = JSON.parse('{"k":7}');
const xs: P[] = [];
xs.push({ b: n });
xs.unshift({ b: x }, { b: x });
xs.push({ b: x });
console.log(xs.length, typeof xs[0].b, typeof xs[3].b, JSON.stringify(xs));
console.log(xs[0].b.k, xs[1].b.k, xs[3].b.k);
console.log(xs[0].b === x, xs[3].b === xs[1].b);
xs[0].b.k = 9;
console.log(x.k, xs[3].b.k);
function kinds(ys: P[]): string {
  return ys.map((y) => typeof y.b).join(",");
}
console.log(kinds(xs.slice(0, 2)), kinds([xs[3]]), JSON.stringify(xs[2]));
