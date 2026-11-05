// Objects that hold a class's fields in another order reach the class
// type through parameters, return values, arrays and nullable slots,
// as instances of another class nested in a field, and as objects of
// no class; a write through the class type is seen through the
// object's own type.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + this.y + 100;
  }
}
class P {
  y = 7;
  x = 2;
  sum(): number {
    return this.x * 1000 + this.y;
  }
  own(): string {
    return "P(" + this.x + "," + this.y + ")";
  }
}
type R = { y: number; x: number; sum(): number };

function bump(v: N): N {
  v.x += 1;
  return v;
}
const p = new P();
bump(p);
bump(p);
console.log("seen", p.own(), p.sum());

const r: R = { y: 3, x: 4, sum: () => 5 };
console.log("anon-param", bump(r).x, r.x, r.y);

function rs(): R[] {
  return [{ y: 1, x: 2, sum: () => 3 }, r];
}
const fromAnon: N[] = [];
for (const e of rs()) fromAnon.push(e);
fromAnon.push(r, new P());
console.log("anon-elem", fromAnon.map((e) => e.x + ":" + e.y + ":" + e.sum()).join(" "));

function pick(k: number): N | null {
  const o: R | null = k > 0 ? r : null;
  return o;
}
const got = pick(1);
console.log("anon-nullable", got ? got.x + got.y : -1, pick(0) === null);

class Outer {
  n: N;
  tag = "o";
  constructor(n: N) {
    this.n = n;
  }
}
class OuterP {
  tag = "op";
  n: P = new P();
}
const op = new OuterP();
const outer: Outer = op;
outer.n.y = 70;
console.log("nested", outer.tag, outer.n.x, outer.n.y, outer.n.sum(), op.n.own());
const outers: Outer[] = [new Outer(new N()), op];
for (const o of outers) console.log("nested-elem", o.tag, o.n.x, o.n.y, o.n.sum());

class Q extends P {
  z = 9;
}
const q: N = new Q();
q.y = 1;
console.log("sub", q.x, q.y, q.sum());
