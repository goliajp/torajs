// An array, a field and a map of one class seen through another class's
// type that holds the same fields in another order: an instance of the
// other class stored through the alias is read back through the
// container's own type by name, and runs its own methods.
class N {
  x = 1;
  y = 10;
  f(): number {
    return this.x + 100;
  }
}
class P {
  y = 7;
  x = 2;
  f(): number {
    return this.y + 200;
  }
}

const ps: P[] = [new P()];
const ns: N[] = ps;
ns.push(new N());
console.log(ps[1].x, ps[1].y, ps[1].f());
console.log(ps[0].x, ps[0].y, ps[0].f(), ns[0].x, ns[1].y, ns[0].f());
ps.push(new P());
console.log(ns[2].x, ns[2].f(), ns.length);
let sum = 0;
for (const p of ps) sum += p.x * 1000 + p.y + p.f();
console.log(sum);

class H {
  n: N = new N();
}
class HP {
  n: P = new P();
}
const hp = new HP();
const h: H = hp;
h.n = new N();
console.log(hp.n.y, hp.n.x, hp.n.f(), h.n.x);
hp.n = new P();
console.log(h.n.x, h.n.y, h.n.f());

const pm: Map<string, P> = new Map();
pm.set("a", new P());
const nm: Map<string, N> = pm;
nm.set("b", new N());
const b = pm.get("b");
console.log(b ? b.x : -1, b ? b.y : -1, b ? b.f() : -1, pm.get("a")?.x);

function fill(xs: N[]): void {
  xs.push(new N());
}
const qs: P[] = [];
fill(qs);
console.log(qs[0].x, qs[0].y, qs[0].f());
