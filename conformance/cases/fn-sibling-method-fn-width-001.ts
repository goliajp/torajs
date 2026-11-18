// functions of different number widths handed to a method that
// unrelated classes both declare
type F = (x: number) => number
function inc(x: number): number { return x + 1 }
function half(x: number): number { return x / 2 }
class P { each(cb: F): number { return cb(1) } }
class Q { each(cb: F): number { return cb(2) + 10 } }
function run(q: Q, p: P, t: number): void {
  console.log(q.each(inc), p.each(half))
  console.log(q.each(inc), p.each((x) => x * t), p.each(inc))
  console.log(q.each(inc), p.each((x: number): number => x / t), p.each(half))
}
run(new Q(), new P(), 4)
function main(t: number): void {
  console.log(new P().each((x) => x * t), new Q().each(inc))
  console.log(new Q().each(inc), new P().each(half))
}
main(4)
class Base { m(cb: F): number { return cb(3) } }
class Sub extends Base { m(cb: F): number { return cb(4) + 1 } }
function viaBase(b: Base): number { return b.m(half) }
console.log(viaBase(new Base()), viaBase(new Sub()), new Sub().m(inc))
