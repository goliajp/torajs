// a named function handed to a method that unrelated classes both
// declare, through receivers whose class the call itself does not name
type F = (x: number) => number
function inc(x: number): number { return x + 1 }
function dec(x: number): number { return x - 1 }
class P { each(cb: F): number { return cb(1) } }
class Q { each(cb: F): number { return cb(2) + 10 } }
class R { each(cb: any): number { return cb(3) + 100 } }
function mk(): Q { return new Q() }
class H { q: Q = new Q() }
const q = new Q()
const qs: Q[] = [new Q()]
const h = new H()
console.log(new Q().each(inc), new P().each(inc))
console.log(q.each(inc), mk().each(inc), h.q.each(inc), qs[0].each(inc))
const c = qs.length > 0
console.log(new Q().each(c ? inc : dec), new P().each(c ? dec : inc))
console.log(new R().each(inc))
class Box<T> {
  v: T
  constructor(v: T) { this.v = v }
  each(cb: F): number { return cb(4) }
}
console.log(new Box<number>(1).each(inc))
class S { then(cb: F): number { return cb(5) } }
class U { then(cb: F): number { return cb(6) + 10 } }
function mkU(): U { return new U() }
console.log(mkU().then(inc), new S().then(inc))
