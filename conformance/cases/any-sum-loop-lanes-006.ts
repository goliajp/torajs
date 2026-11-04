// `any` sums whose int32-ness flips within one loop: an int total
// that meets a double and then ints again, a double sum that lands on
// an integer, an int total that overflows int32, a string met after
// the total turned double, and a total read inside the loop after
// the flip.

function show(label: string, v: any) {
  console.log(label, String(v), typeof v, Object.is(v, -0) ? '-0' : '')
}

// int, then a double, then ints again: every partial total printed
{
  const xs: any[] = [1, 2, 3, 0.5, 4, 5, -0.5, 7, 2147483647, 1, -2147483648]
  let total: any = 0
  const seen: string[] = []
  for (let i = 0; i < xs.length; i = i + 1) {
    total = total + xs[i]
    seen.push(String(total))
  }
  console.log('flip', seen.join(','))
  show('flip-total', total)
}

// a double sum that is an integer stays a number and keeps adding
{
  const xs: any[] = [0.25, 0.75, 1, -2, 3]
  let total: any = 0
  for (let i = 0; i < 25; i = i + 1) {
    total = total + xs[i % 5]
  }
  show('integral-double', total)
}

// an int total that leaves int32 range, then meets ints
{
  const xs: any[] = [1073741824, 1073741824, 5, -2147483648, 3]
  let total: any = 0
  for (let i = 0; i < 15; i = i + 1) {
    total = total + xs[i % 5]
  }
  show('overflow', total)
}

// a string after the total turned double, then numbers again
{
  const xs: any[] = [1, 1.5, 2, 'x', 3, 4.5]
  let total: any = 0
  for (let i = 0; i < 12; i = i + 1) {
    total = total + xs[i % 6]
  }
  show('string-late', total)
}

// the total read on every trip, before and after the flip
{
  const xs: any[] = [2, 4, 6, 0.5, 8, 10]
  let total: any = 0
  let over = 0
  for (let i = 0; i < 60; i = i + 1) {
    total = total + xs[i % 6]
    if (total > 100) over = over + 1
  }
  show('read-total', total)
  console.log('read-over', over)
}

// -0 and NaN met after the flip
{
  const xs: any[] = [0, -0, 0.5, -0.5, -0, NaN, 1]
  let total: any = -0
  const seen: string[] = []
  for (let i = 0; i < xs.length; i = i + 1) {
    total = total + xs[i]
    seen.push(String(total) + (Object.is(total, -0) ? '!' : ''))
  }
  console.log('signed', seen.join(','))
}
