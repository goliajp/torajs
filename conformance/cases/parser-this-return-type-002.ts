// A method declared to return `this` answers the receiver's own class
// (polymorphic `this`): a subclass instance passed through an inherited
// or overridden `m(): this` keeps the members only the subclass has.

class A { n: number = 0; inc(): this { this.n++; return this } tag(): string { return "A" } }
class B extends A { inc(): this { this.n += 10; return this } extra(): number { return this.n * 2 } }
const b = new B()
const r = b.inc().inc()
console.log(r.extra(), r.tag())
let x = b.inc()
console.log(x.extra())
const a: A = new B()
console.log(a.inc().n)
class C extends B { more(): this { return this.inc() } }
console.log(new C().more().extra())
function mk(): B { return new B().inc() }
console.log(mk().extra())

// `this | null`
class N { v: number = 1; self(): this | null { return this.v > 0 ? this : null } }
class M extends N { w: number = 2 }
const s = new M().self()
if (s) console.log(s.w)

// inherited `this` method into a subclass-typed binding and array
class Counter { n: number = 0; inc(): this { this.n++; return this } }
class Ext extends Counter { twice(): this { this.inc(); return this.inc() } }
const e: Ext = new Ext().inc()
console.log(e.twice().n)
const arr: Ext[] = [new Ext().inc(), e.twice()]
console.log(arr.length, arr[1].n)

// generic base
class G<T> { v: T; constructor(v: T) { this.v = v } set(v: T): this { this.v = v; return this } }
class H extends G<number> { dbl(): number { return this.v * 2 } }
console.log(new H(3).set(5).dbl())
