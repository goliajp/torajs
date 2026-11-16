// Loops that come close to a plain counter fill and are not one: a
// scaled value, a step of 2, a skipped index, two arrays, an offset.

function nearmiss(n: number): void {
  const a: number[] = []
  for (let i = 0; i < n; i++) a.push(i * 2)
  const b: number[] = []
  for (let i = 0; i < n; i += 2) b.push(i)
  const c: number[] = []
  for (let i = 0; i < n; i++) {
    if (i === 5) continue
    c.push(i)
  }
  const d: number[] = []
  const e: number[] = []
  for (let i = 0; i < n; i++) {
    d.push(i)
    e.push(i)
  }
  const f: number[] = []
  for (let i = 1; i < n; i++) f.push(i - 1)
  console.log(a.length, a[n - 1], b.length, b[b.length - 1], c.length, c[c.length - 1])
  console.log(d.length, d[n - 1], e.length, e[n - 1], f.length, f[f.length - 1])
}

const extra = process.argv.length > 100 ? 1 : 0
nearmiss(9 + extra)
nearmiss(17 + extra)
