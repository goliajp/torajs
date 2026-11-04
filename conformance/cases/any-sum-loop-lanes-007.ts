// `any` sums over elements that may be doubles, each addend order:
// int-only elements, doubles only, int and double mixed, -0 and NaN
// and infinities, sums leaving int32 range, a string met halfway, and
// a total that enters the loop already holding a double.

function show(label: string, v: any) {
  console.log(label, String(v), typeof v, Object.is(v, -0) ? '-0' : '')
}

function sum(label: string, xs: any[], start: any, trips: number) {
  let total: any = start
  for (let i = 0; i < trips; i = i + 1) {
    total = total + xs[i % xs.length]
  }
  show(label, total)
  let back: any = start
  for (let i = 0; i < trips; i = i + 1) {
    back = xs[i % xs.length] + back
  }
  show(label + '-rev', back)
}

const ints: any[] = []
for (let j = 0; j < 50; j = j + 1) ints.push(j - 20)
sum('int-only', ints, 0, 1000)

const halves: any[] = []
for (let j = 0; j < 50; j = j + 1) halves.push(j + 0.5)
sum('doubles', halves, 0, 1000)
sum('doubles-from-double', halves, 0.25, 1000)

sum('mixed', [1, 0.5, 2, -0.5, 3, 7], 0, 600)
sum('integral-doubles', [0.5, 0.5, 1.5, -2.5], 0, 401)
sum('int-then-double', [3, 4, 5, 6, 0.125], 0, 9)

sum('neg-zero', [-0, -0], -0, 10)
sum('neg-zero-int-start', [-0, -0.0], 0, 10)
sum('neg-zero-cancel', [0.5, -0.5], -0, 7)
sum('nan', [1, NaN, 2], 0, 30)
sum('inf', [1, Infinity, 2, -1.5], 0, 30)
sum('inf-cancel', [Infinity, -Infinity], 0, 5)

sum('overflow-int', [2147483647, 1, 2147483647], 0, 30)
sum('underflow-int', [-2147483648, -1, 0.5], 0, 30)
sum('back-into-int', [2147483647, 1, -1, -2147483647], 0, 41)
sum('big-doubles', [1e300, 1e300, -1e300], 0, 20)

// a string halfway: the sum turns into a string and goes on as one
sum('string', [1.5, 2, 'x', 3, 0.25], 0, 12)
sum('string-start', [1.5, 2], 'a', 4)

// the total read in the loop and after it
{
  const xs: any[] = [0.5, 1, 1.5, 2]
  let total: any = 0
  let peaks = 0
  for (let i = 0; i < 200; i = i + 1) {
    total = total + xs[i & 3]
    if (total === 10) peaks = peaks + 1
  }
  show('read-inside', total)
  console.log('peaks', peaks)
}
