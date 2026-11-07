// a class object or prototype read off an instance hands the class to any
class C { m(x: number): string { return typeof x } }
const c = new C()
console.log(c.m(1))
const names: any[] = ["constructor", "__proto__"]
const k: "m" = names[0]
const K: any = c[k]
console.log(new K().m("s"))
const k2: "m" = names[1]
const p: any = c[k2]
console.log(p.m("s"))
class D { m(x: number): string { return typeof x } }
const d = new D()
console.log(d.m(2))
const D2: any = d["constructor"]
console.log(new D2().m("s"))
class E { m(x: number): string { return typeof x } }
const e = new E()
console.log(e.m(3))
const ep: any = e["__proto__"]
console.log(ep.m("s"))
class F { m(x: number): string { return typeof x } }
const f = new F()
console.log(f.m(4))
const fp: any = Object.getPrototypeOf(f)
console.log(fp.m("s"))
class G { m(x: number): string { return typeof x } }
const g = new G()
console.log(g.m(5))
const gp: any = Reflect.getPrototypeOf(g)
console.log(gp.m("s"))
class H { m(x: number): string { return typeof x } }
const h = new H()
console.log(h.m(6))
const H2: any = h.constructor
console.log(new H2().m("s"))
const xs: H[] = [h]
const i = 0
console.log(xs[i].m(7))
class J { m(x: number): string { return typeof x } }
const j = new J()
console.log(j.m(8))
const jp: any = j.__proto__
console.log(jp.m("s"))
