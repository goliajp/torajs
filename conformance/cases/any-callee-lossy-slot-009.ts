// an instance method called with an empty spread binds a missing argument
class Q2 { m(x: number) { return String(x) } }
const e: number[] = []
console.log(new Q2().m(...e))
const f: number[] = [4]
console.log(new Q2().m(...f))
class Q3 { m(x: bigint) { return typeof x } }
const g: bigint[] = []
console.log(new Q3().m(...g))
