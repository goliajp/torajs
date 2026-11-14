// A global object read by a function is an `any` binding, so the
// array it is put into holds `any` elements; a typed object stored
// into that array by index keeps its own nested number field, which a
// typed callback must read at the same width.
type P = { b: { k: number } };
const g = { b: { k: 7 } };
const g9 = { b: { k: 9 } };
const xs: P[] = [g];
xs.unshift(g);
xs[1] = g9;
function f(): P {
  return g;
}
console.log(f().b.k, xs.map((x) => x.b.k).join(","));
xs.forEach((x) => console.log(x.b.k + 1));
console.log(xs.filter((x) => x.b.k > 8).length);
