// Object.assign onto a value of a class type that holds an instance of
// another class laying the fields out elsewhere: each heap value lands
// where the instance's own methods read it.

class B { v = 1 }
class S {
  s = "a";
  n = 0;
  f: () => number = () => 1;
  xs: number[] = [1];
  m: Map<string, number> = new Map();
  b: B = new B();
  run(): number { return this.f() + this.xs.length + this.m.size + this.b.v + this.n; }
}
class T {
  b: B = new B();
  xs: number[] = [2, 3];
  n = 0;
  m: Map<string, number> = new Map();
  f: () => number = () => 2;
  s = "t";
  run(): number { return this.f() + this.xs.length + this.m.size + this.b.v + this.n; }
}

const s: S = new T();
const nm = new Map<string, number>();
nm.set("k", 1);
const nb = new B();
nb.v = 100;
const nxs: number[] = [9, 9, 9, 9];
const back = Object.assign(s, { f: () => 40, xs: nxs, m: nm, b: nb, n: 1000, s: "q" });
console.log(s.run(), s.f(), s.xs.length, s.m.size, s.b.v, s.s, back === s);
s.xs.push(1);
nb.v = 5;
console.log(nxs.length, s.xs === nxs, s.m === nm, s.b === nb, s.run());
const t = new T();
Object.assign(t, { b: nb });
console.log(t.run(), t.b === nb);
