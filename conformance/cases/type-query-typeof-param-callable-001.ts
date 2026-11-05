// a parameter annotation sees the function and class declarations of
// the body, never its variables
function g(n: number): number {
  return n * 2
}
function f(cb: typeof g) {
  function g(s: string): string {
    return s
  }
  return cb("hi")
}
console.log(f((s) => s + "!"))

const m: number = 3
function p(x: typeof m) {
  const m = "inner"
  return x + 1
}
console.log(p(4))
