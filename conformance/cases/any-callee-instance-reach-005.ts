// a local binding spelled like a builtin answers instanceof with its own handler
class M { m(x: number): string { return typeof x } }
const mm = new M()
console.log(mm.m(1))
function f() {
  const Map: any = { [Symbol.hasInstance](v: any) { console.log(v.m("s")); return true } }
  return mm instanceof Map
}
console.log(f())
class P { m(x: number): string { return typeof x } }
const pp = new P()
console.log(pp.m(2))
function g(Array: any): boolean {
  return pp instanceof Array
}
console.log(g({ [Symbol.hasInstance](v: any) { console.log(v.m("t")); return false } }))
class Q { m(x: number): string { return typeof x } }
const qq = new Q()
console.log(qq.m(3))
function h() {
  const Set: any = { [Symbol.hasInstance](v: any) { console.log(v.m("u")); return true } }
  const k = () => qq instanceof Set
  return k()
}
console.log(h())
