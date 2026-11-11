// An `any` argument into a heap-typed parameter of a by-name method
// binds as passed: with an override below the receiver's class, and
// with none.

class H {
  m(x: number[]): string {
    return "H" + typeof x + Array.isArray(x)
  }
  k(o: { a: number }): string {
    return "H" + typeof o
  }
}
class K extends H {
  m(x: number[]): string {
    return "K" + typeof x + Array.isArray(x)
  }
  k(o: { a: number }): string {
    return "K" + typeof o + (o as any).a
  }
}
const h: H = new K()
const v: any = "str"
console.log(h.m(v))
const w: any = [1, 2]
console.log(h.m(w))
const o: any = { a: "q" }
console.log(h.k(o))

const k: K = new K()
console.log(k.m(v))
console.log(k.m(w))
class G {
  m(x: number[]): string {
    return "G" + typeof x + Array.isArray(x)
  }
}
const g: G = new G()
console.log(g.m(v), g.m(w))
class L {
  n(x: number[]): string {
    return "L" + typeof x + Array.isArray(x)
  }
}
class M extends L {
  n(x: number[]): string {
    return "M" + typeof x + Array.isArray(x)
  }
}
const l: M = new M()
console.log(l.n(v), l.n(w))
