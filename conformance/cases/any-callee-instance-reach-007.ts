// an instance on the right of instanceof answers with its class's handler
class M { m(x: number): string { return typeof x } }
class H {
  [Symbol.hasInstance](v: any): boolean {
    console.log(v.m("s"))
    return true
  }
}
const mm = new M()
console.log(mm.m(1))
const h = new H()
console.log(mm instanceof h)
class N { m(x: number): string { return typeof x } }
class G {
  k(x: number): string { return typeof x }
  [Symbol.hasInstance](v: N): boolean {
    console.log(v.m(2), this.k(3))
    return false
  }
}
const nn = new N()
console.log(nn.m(4))
const g = new G()
console.log(g.k(5))
console.log(nn instanceof g)
class K {
  [Symbol.hasInstance](v: number): boolean {
    console.log(typeof v)
    return v === 1
  }
}
const k = new K()
console.log(k[Symbol.hasInstance](1))
console.log(nn instanceof k)
