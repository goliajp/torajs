// an optional call whose callee hands back a plain function: the
// value boxes as the function's one object, so identity and the
// property bag agree with the named spelling
type F = (x: number) => number
type G = (c: boolean) => F
function inc(x: number): number { return x + 1 }
function dbl(x: number): number { return x * 2 }
function pick(c: boolean): F { return c ? inc : dbl }
function run(g: G | null, c: boolean): any { return g?.(c) }
function run2(g: G | undefined, c: boolean): any { return g?.(c) }
const a = run(pick, true)
console.log(typeof a, a(4), a === inc, a === dbl, run(null, true))
const b = run2(pick, false)
console.log(b(4), b === dbl, b === a, run2(undefined, false))
;(inc as any).tag = 'i'
console.log(a.tag, run(pick, true).tag, run(pick, false).tag)
console.log(run(pick, true) === run(pick, true))
