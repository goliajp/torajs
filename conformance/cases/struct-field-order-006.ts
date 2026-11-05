// An object of no class held in a field of a class type, read back by
// name through a receiver of another class that lays that field out
// elsewhere, is the object itself: a write through it is seen through
// every other way to the object.
class N {
  x = 1;
  y = 10;
}
class H {
  k = 0;
  n: N = new N();
}
class HP {
  n: N = new N();
  k = 1;
}
const hp = new HP();
const h: H = hp;
const o: { y: number; x: number } = { y: 3, x: 4 };
hp.n = o;
const a = h.n;
a.x = 99;
console.log(o.x, h.n.x, hp.n.x, a === o, h.n === o, hp.n === h.n);
h.n.y = 55;
console.log(o.y, a.y, hp.n.y);

const many: H[] = [];
for (let i = 0; i < 4; i++) {
  const q = new HP();
  q.n = { y: i, x: i * 10 };
  many.push(q);
}
let total = 0;
for (const m of many) {
  m.n.x += 1;
  total += m.n.x + m.n.y;
}
console.log(total, many[3].n.x, many.length);
