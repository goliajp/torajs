// an instance tested against a class with its own handler is handed to it
class M { m(x: number): string { return typeof x } }
class Q {
  static [Symbol.hasInstance](v: any): boolean {
    console.log(v.m("s"))
    return true
  }
}
const mm = new M()
console.log(mm.m(1))
console.log(mm instanceof Q)
class N { m(x: number): string { return typeof x } }
class R {}
const n = new N()
console.log(n.m(2), n instanceof R)
