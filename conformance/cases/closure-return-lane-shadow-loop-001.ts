// A loop variable shares its name with a block's `const c` holding a
// closure literal: the first `return c` hands back an array element,
// so the return keeps the lane the element has.
type F = (x: number) => number
const f: F = (x) => x + 1
function inc(x: number): number {
  return x + 10
}
function pick(fs: (() => F)[]): () => F {
  for (const c of fs) return c
  {
    const c = () => f
    return c
  }
}
console.log(pick([() => inc])()(1), pick([])()(1))
