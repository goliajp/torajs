// Same shape as 001, the typed object entering by `push`.
type P = { b: { k: number } };
const g = { b: { k: 7 } };
const g8 = { b: { k: 8 } };
const xs: P[] = [g];
xs.unshift(g);
xs.push(g8);
function f(): P {
  return g;
}
console.log(f().b.k, xs.map((x) => x.b.k).join(","));
xs.forEach((x) => console.log(x.b.k * 2));
console.log(xs.some((x) => x.b.k === 8));
