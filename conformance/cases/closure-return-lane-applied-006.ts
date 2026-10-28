// A null or undefined literal on one arm of a choice beside a declared
// function hands out no closure cell: the binding keeps the declared
// function's direct pointer, and calling it runs that function.
type F = (x: number) => number

function inc(x: number): number {
  return x + 10
}
const pick = (b: boolean) => b

const t1: F | null = pick(true) ? null : inc
const t2: F | null = pick(false) ? null : inc
const t3: F | null = pick(true) ? inc : null
const t4: F | null = pick(false) ? inc : null
console.log(t1 === null ? "null" : t1(1), t2 === null ? "null" : t2(1), t3 === null ? "null" : t3(1), t4 === null ? "null" : t4(1))
const u1: F | undefined = pick(true) ? undefined : inc
const u2: F | undefined = pick(false) ? undefined : inc
const u3: F | undefined = pick(false) ? inc : undefined
console.log(u1 === undefined ? "undefined" : u1(1), u2 === undefined ? "undefined" : u2(1), u3 === undefined ? "undefined" : u3(1))
const n1: F = null ?? inc
const n2: F = undefined ?? inc
const o1: F = null || inc
const o2: F = undefined || inc
console.log(n1(1), n2(1), o1(1), o2(1))
console.log(t2 === inc, n1 === inc, o1.name)

// the same choices inside a function body
function local(c: boolean): number {
  const a: F | null = c ? null : inc
  const b: F | null = c ? inc : null
  const d: F = null ?? inc
  const e: F = null || inc
  return (a === null ? 0 : a(1)) + (b === null ? 0 : b(2)) + d(3) + e(4)
}
console.log(local(true), local(false))
