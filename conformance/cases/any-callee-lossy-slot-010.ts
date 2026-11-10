// a key called off any binds what is passed in every class whose instances reach any
class A { m(x: number): string { return typeof x + ":" + String(x) } }
class B { m(x: number): string { return typeof x + ":" + String(x) } }
class C { m(x: bigint): string { return typeof x } }
class D { m(x: Date): string { return typeof x } }
class E { m(x: number): string { return typeof x } }
class H { e: E = new E() }
class F { m(x: number): string { return typeof x } }
class G { m(x: number): string { return typeof x } }
class Q { m(x: number): string { return typeof x + ":" + String(x) } }
const a = new A()
const b = new B()
const c = new C()
const q = new Q()
console.log(a.m(1), b.m(2), c.m(3n), q.m(4))
const o: any = a
console.log(o.m(), o.m("s"))
function pass(v: any) { return v.m() }
console.log(pass(c))
const box: any[] = [new D()]
console.log(box[0].m())
const mk = (): B => b
const g: any = mk
console.log(g().m("x"))
const h: any = new H()
console.log(h.e.m())
const K: any = F
console.log(new K().m())
const gs: G[] = [new G()]
const gv: any = gs
console.log(gv[0].m())
console.log(q.m(5))
