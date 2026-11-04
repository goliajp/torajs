// a program may declare names spelled like the ones a generic function
// type's parameters read as; its own declarations keep their meaning
type __gT0 = number
class __gT1 {
  v: number
  constructor(v: number) {
    this.v = v
  }
}

const id: <T>(x: T) => T = x => x
const n: __gT0 = id(41) + 1
const b: __gT1 = new __gT1(n)
console.log(n, b.v, b instanceof __gT1, __gT1.name)

function twice(f: <U>(u: U) => U, c: __gT1): number {
  return f(c).v * 2
}
console.log(twice(u => u, b))

// a class of that spelling that names itself in a field
class __gT2 {
  next: __gT2 | null
  n: number
  constructor(n: number, next: __gT2 | null) {
    this.n = n
    this.next = next
  }
}
const chain = new __gT2(1, new __gT2(2, null))
const keep: <V>(v: V) => V = v => v
console.log(keep(chain).n, chain.next === null ? -1 : chain.next.n)
