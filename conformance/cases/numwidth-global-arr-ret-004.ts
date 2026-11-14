// All three ways in one array, as the original report spelled it.
type P = { b: { k: number } };
const g = { b: { k: 7 } };
const g8 = { b: { k: 8 } };
const g9 = { b: { k: 9 } };
const xs: P[] = [g];
xs.push(g8);
xs.unshift(g, g);
xs[1] = g9;
function f(): P {
  return g;
}
console.log(f().b.k, xs.map((x) => x.b.k).join(","));
let s = 0;
xs.forEach((x) => {
  s += x.b.k;
});
console.log(s);
