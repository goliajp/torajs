// Fill loops at the edge of the integer range a double holds
// exactly, and with a bound that is a fraction, NaN, negative or
// Infinity.

function big(start: number, n: number, k: number): void {
  const xs: number[] = []
  for (let i = start; i < start + n; i++) xs.push(i)
  console.log(xs.length, xs.join(','))
  const ys: number[] = []
  for (let i = 0; i < k; i++) {
    ys.push(i)
    if (i > 40) break
  }
  console.log(ys.length, ys[ys.length - 1])
  const zs: number[] = []
  for (let i = 0; i < n; i++) zs.push(i)
  const w = zs.pop()
  console.log(zs.length, w, zs[zs.length - 1])
}

const shift = process.argv.length > 100 ? 1 : 0
const runs: [number, number, number][] = [
  [9007199254740988, 4, 8.5],
  [9007199254740982, 10, NaN],
  [9007199254740990, 3, -3],
  [-5, 12, Infinity],
  [0, 17, 17],
  [2147483640, 16, 8],
]
for (const [start, n, k] of runs) big(start + shift, n + shift, k)
