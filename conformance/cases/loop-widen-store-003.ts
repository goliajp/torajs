// A fill loop whose slots end up holding doubles (the array is popped
// afterwards), so each counter value is converted on the way in.

function fillf(n: number): void {
  const xs: number[] = []
  for (let i = 0; i < n; i = i + 1) xs.push(i)
  console.log(xs.length, xs[0], xs[n - 1], xs[n >> 1])
  let total = 0
  let mix = 0
  while (xs.length > 0) {
    const x = xs.pop()!
    total = total + x
    mix = (mix * 31 + x) % 1000000007
  }
  console.log(total, mix)
}

const extra = process.argv.length > 100 ? 1 : 0
for (const n of [0, 7, 8, 9, 17, 1000, 1000003]) fillf(n + extra)
