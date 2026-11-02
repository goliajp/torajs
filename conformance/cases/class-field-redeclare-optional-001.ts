// a subclass redeclares an inherited optional field as its required
// type: the instance keeps the parent's slot, read and written through
// either class's view
class P {
  x?: number;
  s?: string;
  get() {
    return this.x;
  }
  str() {
    return this.s;
  }
}
class Q extends P {
  x: number = 3;
  s: string = "q";
  inc() {
    this.x = this.x + 0.5;
    return this.x;
  }
}
class R extends P {
  x: number;
}
const q = new Q();
const p: P = q;
console.log(q.x, p.x, q.get(), q.str(), p.s);
console.log(q.inc(), p.x, q.get());
p.x = undefined;
console.log(q.get(), p.x);
const r = new R();
console.log(r.x, r.get(), Object.keys(r).join(","));
r.x = 8.25;
console.log(r.get(), (r as P).x, r.x + 1);
const ps: P[] = [new P(), q, r];
console.log(ps.map((v) => String(v.x)).join(","));

class A {
  x?: number | undefined;
  y?: number | null;
  b?: boolean;
  read() {
    return [this.x, this.y, this.b];
  }
}
class B extends A {
  x: number = 2;
  y: number = 4.5;
  b: boolean = true;
  twice() {
    return this.x * 2 + this.y;
  }
}
const b = new B();
console.log(b.twice(), JSON.stringify(b.read()));
const a: A = b;
a.x = undefined;
a.y = null;
console.log(JSON.stringify(b.read()), String(b.x), String(b.y));
a.y = 1.25;
a.x = 3;
console.log(b.twice(), b.b && 1);
class C extends B {
  y: number = 0.5;
}
const c = new C();
console.log(c.twice(), JSON.stringify((c as A).read()));
