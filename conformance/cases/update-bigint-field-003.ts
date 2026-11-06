// An update of a bigint field whose name another class's field shares.
// A typed store of an any-lane value into G's `n` reaches only G's
// instances, so F's `n` steps as a bigint; a store through an any
// receiver may reach any object, so H's `n` steps through the any lane.
class F {
  n: bigint;
  constructor() {
    this.n = 5n;
  }
}
class G {
  n: number;
  constructor() {
    this.n = 1;
  }
}
const v: any = JSON.parse('"x"');
const g = new G();
g.n = v;
const f = new F();
const r = f.n++;
++f.n;
console.log(r, f.n, typeof f.n, f.n * 2n, g.n, typeof g.n);
for (let i = 0; i < 3; i++) f.n--;
console.log(f.n, typeof f.n);

class H {
  m: bigint;
  constructor() {
    this.m = 7n;
  }
}
class K {
  m: number;
  constructor() {
    this.m = 2;
  }
}
const k = new K();
(k as any).m = "y";
const h = new H();
const s = h.m++;
console.log(s, h.m, typeof h.m, h.m + 1n, k.m, typeof k.m);
const hs: H[] = [];
hs.push(new H());
hs.push(h);
hs[0].m--;
--hs[1].m;
console.log(hs[0].m, hs[1].m, typeof hs[1].m, hs[1] === h);
