// An optional call through a nullable binding of a plain function
// type: a nullish callee answers undefined without evaluating the
// arguments, any other is called through its signature.
type F = (x: number) => number
type S = (s: string, n: number) => string
type V = (x: number) => void
function inc(x: number): number {
  return x + 10
}
function rep(s: string, n: number): string {
  return s.repeat(n)
}
let seen = 0
function note(x: number): void {
  seen += x
}
function run(g: F | null): any {
  return g?.(1.5)
}
console.log(run(inc), run(null))
const h: F | undefined = undefined
console.log(h?.(2))
function str(g: S | undefined, n: number): any {
  return g?.('ab', n)
}
console.log(str(rep, 2), str(undefined, 3), typeof str(rep, 0))
let evals = 0
function arg(): number {
  evals += 1
  return 0.25
}
function side(g: V | null): any {
  return g?.(arg())
}
console.log(side(null), evals, side(note), evals, seen)
const pick = (c: boolean): F | null => (c ? inc : null)
console.log(pick(true)?.(-0.5), pick(false)?.(arg()), evals)
