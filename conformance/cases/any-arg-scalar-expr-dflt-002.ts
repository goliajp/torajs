// An `any` argument that is `undefined` at run time runs every default
// from the first expression default on, once, in the callee and in
// parameter order (§10.2.11); other values bind as passed (§10.2.1.3).

let log: string[] = []
function tick(s: string): number {
  log.push(s)
  return log.length
}
function two(a: number = tick("a"), b: number = tick("b") + 10) {
  return a + ":" + b
}
const u: any = undefined
const nl: any = null
const s5: any = "5"
console.log(two(u), two(u, u), two(3, u), two(s5), two(nl), log.join(","))
function sb(x: string = "q" + tick("s"), y: boolean = x.length > 2) {
  return typeof x + x + y
}
console.log(sb(u), sb("abc"), sb(s5), sb(u, u))
function bo(x: boolean = tick("bo") > 0) {
  return typeof x + String(x)
}
console.log(bo(u), bo(nl), bo(true), bo(s5))
let base = 100
function outer(x: number = base * 2) {
  return x
}
base = 7
console.log(outer(u), outer(5), outer())
class K {
  static n: number = 4
  constructor(public v: number = K.n + 1) {}
  m(x: bigint = 7n, y: string = String(x)) {
    return typeof x + y
  }
  static sm(x: number = Math.max(1, 9)) {
    return x
  }
}
console.log(new K(u).v, new K(s5).v, new K().v, new K(u).m(u), new K(3).m(u, u), K.sm(u), K.sm(nl))
const arrow = (x: number = Math.floor(9.9)) => x
console.log(arrow(u), arrow(nl), arrow(s5))
let sum = 0
function hot(x: number = Math.floor(1.5)) {
  return x + 1
}
const xs: any[] = [1, 2, undefined, 4]
for (let i = 0; i < 1000; i++) sum += hot(xs[i % 4])
console.log(sum)
