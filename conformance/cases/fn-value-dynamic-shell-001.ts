// a function that only ever travels as a plain function value, through
// a parameter and a return, joins a slot of fn objects: it crosses as
// its one object, though no other place reads it as a value
type F = (x: number) => number
type G = (c: boolean) => F
function inc(x: number): number { return x + 1 }
function dbl(x: number): number { return x * 2 }
function pick(c: boolean): F { return c ? inc : dbl }
function via(g: G): G { return g }
function run(o: G | undefined, g: G, c: boolean): number {
  const h = o ?? via(g)
  return h(c)(3)
}
console.log(run(undefined, pick, true), run(undefined, pick, false), run((c) => inc, pick, true))
