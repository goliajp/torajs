// A heap field read by name keeps the cell the object holds: through
// an instance of a class laying the field out elsewhere, through the
// run-time copy of a spread, and through an object of no class a cast
// lets into the class.

class Q { v = 1 }
class N { a: number[] = [1]; ps: Q[] = []; y = 2 }
class P { y = 3; ps: Q[] = []; a: number[] = [4] }

const n: N = new P();
n.ps.push(new Q());
const held = n.ps;
held.push(new Q());
n.a.push(5);
console.log(n.ps.length, held === n.ps, n.a.length, n.a[1]);

const o: { a: number[]; ps: Q[]; y: number } = n;
const d = { ...o, w: 1, m(): number { return 7; } };
d.ps.push(new Q());
d.a.push(6);
console.log(d.a[0], d.y, d.w, d.m(), d.ps.length, n.ps.length, d.ps === n.ps, n.a.length);

// an object of no class standing behind a class with heap fields
class B { v = 1 }
class H { y = 0; b: B = new B(); xs: number[] = [] }
const ho: { b: B; y: number; xs: number[] } = { b: new B(), y: 5, xs: [1] };
const h0: H = ho;
console.log(h0.b.v, h0.xs.length);
const parsed: any = JSON.parse('{"y":2,"b":{"v":3},"xs":[4,5]}');
const h: H = parsed as H;
h.b.v = 9;
h.xs.push(6);
console.log(h.b.v, h.xs.length, h.xs[2], h.y);

// one with scalar fields only is the object itself
class S { y = 0; s = "" }
const so: { s: string; y: number } = { s: "k", y: 1 };
const s0: S = so;
const raw: any = JSON.parse('{"s":"j","y":7}');
const s1 = raw as S;
s1.y = 8;
console.log(s0.s, s1.s, raw.y, s1.y);
