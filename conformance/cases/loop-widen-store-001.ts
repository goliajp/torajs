// Counted loops that fill an array with their counter, at every
// length from 0 to 17: each length leaves 0 to 7 slots after the last
// full group of eight. The longest length is only known at run time.

const top = parseInt(process.argv.length > 100 ? '0' : '17', 10)
for (let n = 0; n <= top; n++) {
  const xs: number[] = []
  for (let i = 0; i < n; i++) xs.push(i)
  let s = 0
  for (let i = 0; i < xs.length; i++) s = s * 3 + xs[i]
  const ys: number[] = []
  for (let i = 0; i < xs.length; i++) ys.push(xs[i])
  console.log(n, xs.length, xs[n - 1], s, ys.length, ys[n - 1])
}
