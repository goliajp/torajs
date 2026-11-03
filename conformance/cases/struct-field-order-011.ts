// Object.assign onto a class type that holds an instance of another
// class laying the fields out in another order writes each key by name
// into the instance's own slot, and releases what the slot held as the
// value it is.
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
const t = Object.assign(n, { x: 5 });
console.log(n.x, n.y, t.x, JSON.stringify(n));
Object.assign(n, { y: 6 }, { x: 4 });
console.log(n.x, n.y);

class S {
  a = "a";
  b = "b";
}
class Q {
  b = "q" + String(Date.now() > 0);
  a = "p" + String(Date.now() > 0);
}
let out = "";
for (let k = 0; k < 500; k++) {
  const s: S = new Q();
  Object.assign(s, { a: "z" + String(k) });
  out = s.a + "," + s.b;
}
console.log(out);
