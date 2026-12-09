// an array or function binding that holds an `any` value stored into a
// class field whose type takes it
const c: string[] = JSON.parse('["ab","cd"]');

class B { xs: string[] = []; }
const b = new B();
b.xs = c;
console.log(b.xs.length, b.xs === c, b.xs[1]);

class A { xs: any[] = []; }
const a = new A();
a.xs = c;
console.log(a.xs.length, a.xs[0]);

class R { xs: readonly string[] = []; }
const ro = new R();
ro.xs = c;
console.log(ro.xs.length, ro.xs[0]);

class N { xs: string[] | null = null; }
const n = new N();
n.xs = c;
console.log(n.xs === c, n.xs!.length);

const t0: any = () => 7;
const h: () => number = t0;
class K { f: (x: number) => void = (x) => {}; }
const k = new K();
k.f = h;
k.f(2);
console.log(typeof k.f);

function g(): void {
  const e: string[] = JSON.parse('["ef","gh"]');
  class L { xs: string[] = []; }
  const l = new L();
  l.xs = e;
  console.log(l.xs.join("+"));
}
g();
