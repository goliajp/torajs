// Same shape as 001, the typed object entering as a literal element.
type P = { b: { k: number } };
const g = { b: { k: 7 } };
const g6 = { b: { k: 6 } };
const xs: P[] = [g6, g];
xs.unshift(g);
function f(): P {
  return g;
}
console.log(f().b.k, xs.map((x) => x.b.k).join(","));
xs.forEach((x) => console.log(x.b.k - 1));
console.log(xs.findIndex((x) => x.b.k === 6));
