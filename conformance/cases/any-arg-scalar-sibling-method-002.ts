// A method whose name more than one class declares, handed an `any`
// argument for a parameter with an expression default: an `undefined`
// runs the default in the callee, later defaults after it, in order
// (§10.2.11); another value binds as passed (§10.2.1.3).

let n = 0
function tick(): number {
  n++
  return n * 10
}
class P {
  m(x: number = Math.floor(2.5), y: number = tick()) {
    return typeof x + ":" + x + "," + y
  }
  s(x: string = "p" + tick()) {
    return typeof x + ":" + x
  }
}
class Q {
  m(x: number = Math.floor(7.5), y: number = 1) {
    return "Q" + typeof x + ":" + x + "," + y
  }
  s(x: string = "q" + tick()) {
    return "Q" + typeof x + ":" + x
  }
}
const u: any = undefined
const a: any = "3"
const p = new P()
const q = new Q()
console.log(p.m(u), p.m(a), p.m(u, u), p.m(4), p.m(), n)
console.log(q.m(u), q.m(a, 9), q.m(), p.s(u), p.s(a), q.s(u), q.s(null as any), n)
