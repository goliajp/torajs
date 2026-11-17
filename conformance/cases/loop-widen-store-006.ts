// Fill loops whose array is changed through another name while they
// run, a loop bounded by a length it changes, and one bounded by a
// length that grows with every push.

function alias(n: number): void {
  const xs: number[] = []
  const ys = xs
  for (let i = 0; i < n; i++) {
    xs.push(i)
    if (i === 3) ys.pop()
  }
  console.log(xs.length, ys.length, xs[0], xs[xs.length - 1])
  const src: number[] = []
  for (let i = 0; i < n; i++) src.push(i)
  const out: number[] = []
  let i = 0
  while (i < src.length) {
    out.push(src[i])
    if (i === 3) src.pop()
    i++
  }
  console.log(out.length, src.length, out[out.length - 1])
  const grow: number[] = [0, 1, 2]
  for (let k = 0; k < grow.length && k < n; k++) grow.push(k)
  console.log(grow.length, grow[grow.length - 1])
}

const extra = process.argv.length > 100 ? 1 : 0
alias(9 + extra)
alias(20 + extra)
