// a named function passed as a plain function value comes back out of a
// nullish join as the same function: identity, typeof and calls hold
type F = (x: number) => number
function inc(x: number): number { return x + 1 }
function dbl(x: number): number { return x * 2 }
function choose(o: F | undefined, g: F): F { return o ?? g }
function apply(f: F | undefined, g: F): number { const h = choose(f, g); return h(5) }
console.log(apply(undefined, inc), apply((x) => x - 1, dbl))
const h = choose(undefined, dbl)
console.log(typeof h, h === dbl, h(7))
