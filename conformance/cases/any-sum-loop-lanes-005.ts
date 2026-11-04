// `any` sums whose result and running total are read in either order
// within a trip, and number decodes of every encoding: the total read
// after the sum is formed but before it is stored back, the sum read
// after it is stored, each addend order of an int32 / double / string
// pair, and unary plus over the edges of the double range.

function show(label: string, v: any) {
  console.log(label, String(v), typeof v, Object.is(v, -0) ? '-0' : '')
}

// the old total is read after the new sum exists
{
  const xs: any[] = [1, 0.5, 2, 2.25, 3]
  let total: any = 0
  let seen: any = 0
  for (let i = 0; i < 40; i = i + 1) {
    const s = total + xs[i % 5]
    if (s > 20) seen = seen + total
    total = s
  }
  show('old-total', total)
  show('old-seen', seen)
}

// the sum read after it is stored back, by a second sum
{
  const xs: any[] = [0.5, 1, 1.5]
  let total: any = 0
  let after: any = 0
  for (let i = 0; i < 30; i = i + 1) {
    total = total + xs[i % 3]
    after = after + total
  }
  show('after-total', total)
  show('after-sum', after)
}

// a sum whose result goes to a second cell first
{
  const xs: any[] = [3, 0.75, -1]
  let t: any = 0
  let last: any = 0
  for (let i = 0; i < 25; i = i + 1) {
    const s = t + xs[i % 3]
    last = t
    t = s
  }
  show('via-t', t)
  show('via-last', last)
}

// every addend order of int32, double and string encodings
{
  const vals: any[] = [7, 2.5, 'z', -0, 2147483647, NaN]
  const out: string[] = []
  for (let i = 0; i < vals.length; i = i + 1) {
    for (let j = 0; j < vals.length; j = j + 1) {
      const r = vals[i] + vals[j]
      out.push(String(r) + (Object.is(r, -0) ? '!' : ''))
    }
  }
  console.log(out.join(' '))
}

// unary plus decodes the edges of the double range and the int32s
{
  const vals: any[] = [
    0,
    -0,
    1,
    -1,
    2147483647,
    -2147483648,
    0.5,
    -1.5,
    Infinity,
    -Infinity,
    NaN,
    Number.MAX_VALUE,
    -Number.MAX_VALUE,
    Number.MIN_VALUE,
    2147483648,
    '12',
    '',
    true,
    null,
    undefined,
  ]
  let sum = 0
  const out: string[] = []
  for (let i = 0; i < vals.length; i = i + 1) {
    const n = +vals[i]
    out.push(String(n) + (Object.is(n, -0) ? '!' : ''))
    if (n === n && n !== Infinity && n !== -Infinity) sum = sum + n
  }
  console.log(out.join(' '))
  show('plus-sum', sum)
}
