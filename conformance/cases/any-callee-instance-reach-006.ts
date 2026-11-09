// a local binding spelled like a class answers instanceof with its own handler
class M { m(x: number): string { return typeof x } }
class R {}
const mm = new M()
console.log(mm.m(1), mm instanceof R)
function f(): boolean {
  const R: any = { [Symbol.hasInstance](v: any) { console.log(v.m("s")); return true } }
  return mm instanceof R
}
console.log(f())
