// An integer fill loop read back in full, for lengths around a group
// of eight and two long ones; the lengths come from run time.

function fill(n: number): void {
  const xs: number[] = []
  for (let i = 0; i < n; i++) xs.push(i)
  let sum = 0
  let mix = 0
  for (let i = 0; i < xs.length; i++) {
    sum = sum + xs[i]
    mix = (mix * 31 + xs[i]) % 1000000007
  }
  console.log(xs.length, xs[0], xs[n - 1], sum, mix)
}

const extra = process.argv.length > 100 ? 1 : 0
const lens = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 1000, 1000003]
for (const n of lens) fill(n + extra)
