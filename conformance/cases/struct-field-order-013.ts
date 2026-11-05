// A spread of an object type that may hold an instance of another
// class copies that instance's own keys in its own order, the ones its
// class lays out past the object type's fields included; the literal
// then reads, writes, enumerates and spreads again as that object.
class N {
  x = 1;
  y = 2;
}
class P {
  y = 7;
  x = 8;
  z = 3;
}
const n: N = new P();
const o: { x: number; y: number } = n;
const d = { ...o, w: 1 };
console.log(JSON.stringify(d), d.x, d.y, d.w, Object.keys(d).join(","));
d.x = 40;
d.w += 1;
console.log(d.x, d.w, JSON.stringify(d));
const e = { a: 0, ...d };
console.log(JSON.stringify(e), e.a, e.x);
function rx(v: { x: number }): number {
  return v.x;
}
console.log(rx(d));
const n2: N = d;
console.log(n2.x, n2.y, JSON.stringify(n2));
const { x, ...rest } = o;
console.log(x, JSON.stringify(rest), rest.y);
for (const k in d) console.log(k);

class S {
  s = "a";
  t = "b";
}
class Q {
  t = "q" + String(Date.now() > 0);
  s = "p" + String(Date.now() > 0);
  u = "u";
}
const sq: S = new Q();
const so: { s: string; t: string } = sq;
let acc = "";
for (let k = 0; k < 2000; k++) {
  const c = { ...so, k: "k" + String(k) };
  acc = c.s + c.t + c.k + Object.keys(c).join("");
}
console.log(acc);
const plain = { ...{ x: 3, y: 4 }, w: 5 };
console.log(JSON.stringify(plain), plain.x);
