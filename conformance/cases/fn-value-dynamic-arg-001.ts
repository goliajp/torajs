// a bare function a call hands back is passed to a parameter that
// holds fn objects: it arrives as that function's one object
type F = (x: number) => number
type G = (c: boolean) => F
function inc(x: number): number { return x + 1 }
function dbl(x: number): number { return x * 2 }
function pick(c: boolean): F { return c ? inc : dbl }
function apply(f: F): number { return f(10) }
function keep(f: F): any { return f }
console.log(apply((x) => x * 3), keep((x) => x)(2))
function run(g: G, c: boolean): number { return apply(g(c)) }
function hold(g: G, c: boolean): any { return keep(g(c)) }
console.log(run(pick, true), run(pick, false))
console.log(hold(pick, true) === inc, hold(pick, false) === dbl, hold(pick, true)(1))
let s = 0
for (let i = 0; i < 100000; i++) s += run(pick, (i & 1) === 0)
console.log(s)
