// A heap field written by name through a class type that holds an
// instance of another class laying the field out elsewhere lands in
// the instance's own slot: the instance's own type reads it back,
// and so does the class type it was written through, by name.
class N {
  v = 1;
}
class H {
  k = 5;
  n: N = new N();
  xs: number[] = [1];
  o: N | null = null;
}
class HP {
  o: N | null = new N();
  xs: number[] = [2, 3];
  n: N = new N();
  k = 6;
}
const hp = new HP();
const h: H = hp;
const m = new N();
m.v = 42;
h.n = m;
console.log(hp.n.v, h.n.v, hp.n === m, h.n === m);
h.k = 9;
console.log(hp.k, h.k);

h.xs = [7, 8, 9];
console.log(hp.xs.length, hp.xs[2]);

let maybe: N | null = null;
h.o = maybe;
console.log(hp.o === null, h.o === null);
maybe = new N();
maybe.v = 77;
h.o = maybe;
console.log(hp.o ? hp.o.v : -1, h.o ? h.o.v : -1);

hp.n = new N();
hp.n.v = 3;
console.log(h.n.v, m.v);

const hs: H[] = [new H(), hp];
for (let i = 0; i < hs.length; i++) {
  const fresh = new N();
  fresh.v = 100 + i;
  hs[i].n = fresh;
}
console.log(hs[0].n.v, hp.n.v, (hs[1] as H).n.v);

function put(t: H, v: number): N {
  const x = new N();
  x.v = v;
  t.n = x;
  return t.n;
}
console.log(put(hp, 500).v, hp.n.v, put(new H(), 600).v);
