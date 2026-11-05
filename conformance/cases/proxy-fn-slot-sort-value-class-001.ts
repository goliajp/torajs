// A comparator read out of a function slot that took an `any` value
// sorts an array of small number-only class instances: each element
// is compared and moved whole.
class P {
  x: number;
  y: number;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
  }
}
type C = (a: P, b: P) => number;
const cs: C[] = [(a: P, b: P) => 0];
cs[0] = new Proxy((a: P, b: P) => a.x - b.x, {}) as any;
const ps: P[] = [];
for (let i = 0; i < 40; i++) ps.push(new P((i * 37) % 41, i));
ps.sort(cs[0]);
let ok = true;
for (let i = 1; i < ps.length; i++) if (ps[i - 1].x > ps[i].x) ok = false;
let sum = 0;
for (const p of ps) sum += p.y;
console.log("sorted", ok, ps[0].x, ps[0].y, ps[39].x, ps[39].y, sum);
