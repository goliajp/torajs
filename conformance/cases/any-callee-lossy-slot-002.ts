class C { m(x: bigint): string { return typeof x + ":" + String(x) } }
class D { m(x: Date): string { return typeof x } }
class S { static s(x: bigint): string { return typeof x + ":" + String(x) } static self() { return this } }
class T extends S {}
class U { static s(x: bigint): string { return typeof x } }
class V { static s(x: bigint): string { return typeof x } }
class W { m(x: bigint): string { return typeof x } }
class X { m(x: bigint): string { return typeof x } }
class Y { m(x: number): string { return typeof x + ":" + String(x) } }

const c = new C()
console.log(c.m(1n))
const f: any = c.m
console.log(f.call(c))
console.log(f.call(c, "s"))
const k: string = ["m"][0]
console.log((c as any)[k](7))
function viaAny(o: any) { return o.m("z") }
console.log(viaAny(new D()))
const xs: any[] = [new W()]
console.log(xs[0].m())
console.log(X.prototype.m.call(null, "q"))
const t: any = T
console.log(t.s())
const self: any = S.self()
console.log(self.s("w"))
console.log((U.s as any)())
console.log(V.s.call(null, 5))
const y: any = new Y()
console.log(y.m(), y.m("7"))
