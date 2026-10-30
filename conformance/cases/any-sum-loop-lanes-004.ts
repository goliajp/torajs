// `any` sums that go from int32 to double partway: on the first trip,
// on a middle one and on the last; a double total that comes back to
// an integral value (it stays a double: 0 and -0 are told apart); NaN;
// a string or undefined addend after the total went double; the loop
// left by break, return and throw after the switch; nested loops whose
// inner total switches on every outer trip.

function show(label: string, v: any) {
  console.log(label, String(v), typeof v, Object.is(v, -0) ? '-0' : '', Object.is(v, 0) ? '+0' : '')
}

function sumFrom(xs: any[], n: number): any {
  let total = 0
  for (let i = 0; i < n; i = i + 1) total = total + xs[i % xs.length]
  return total
}

// the first addend is a double: the int phase lasts no trip
show('first', sumFrom([0.5, 1, 2, 3], 9))
// a double in the middle, ints before and after
show('middle', sumFrom([1, 2, 3, 4, 0.25, 5, 6, 7, 8], 9))
// the double on the last trip only
show('last', sumFrom([1, 1, 1, 1, 1, 1, 1, 1, 0.5], 9))
// the double phase comes back to integral values
show('back-to-int', sumFrom([0.5, -0.5, 3, 4], 4))
show('back-to-zero', sumFrom([0.5, -0.5], 2))
show('back-to-zero-many', sumFrom([0.5, -0.5], 1000))
{
  const xs: any[] = [-0.5, 0.5, -0]
  let total: any = -0
  for (let i = 0; i < 3; i = i + 1) total = total + xs[i]
  show('neg-zero', total)
  let t2: any = 0.5
  for (let i = 0; i < 2; i = i + 1) t2 = t2 + [-0.5, -0][i]
  show('pos-zero', t2)
}
// integral doubles past int32 and back
show('wide', sumFrom([1.5, 2147483647, -2147483647, -1.5], 4))
// NaN after the switch, and a NaN first
show('nan-after', sumFrom([0.5, 1, NaN, 2], 4))
show('nan-first', sumFrom([NaN, 1, 2], 3))
// a string, undefined, null after the total went double
show('string-after', sumFrom([0.5, 1, 'x', 2], 4))
show('undef-after', sumFrom([0.5, 1, undefined, 2], 4))
show('null-after', sumFrom([0.5, 1, null, 2.5], 4))
// a later int32 addend to a double total
show('int-after', sumFrom([0.25, 7, 7, 7], 40))
// an array of doubles summed the long way
{
  const xs: any[] = []
  for (let j = 0; j < 100; j = j + 1) xs.push(j + 0.5)
  show('pool', sumFrom(xs, 10007))
}

// break, return and throw after the switch
{
  const xs: any[] = [1, 2, 0.5, 3]
  let total = 0
  for (let i = 0; i < 1000; i = i + 1) {
    total = total + xs[i % 4]
    if (total > 50) break
  }
  show('break', total)
  function upTo(limit: number): any {
    let t = 0
    for (let i = 0; i < 1000; i = i + 1) {
      t = t + xs[i % 4]
      if (t > limit) return t
    }
    return t
  }
  show('return', upTo(30))
  const bad: any = {
    valueOf: () => {
      throw new RangeError('no')
    },
  }
  const ys: any[] = [1, 0.5, 2, 3, bad]
  let t3 = 0
  try {
    for (let i = 0; i < 10; i = i + 1) t3 = t3 + ys[i % 5]
  } catch (e) {
    console.log('threw', e instanceof RangeError, String(t3))
  }
}

// nested: every outer trip starts the inner total at int 0 again
{
  const xs: any[] = [1, 2, 0.5]
  let outer = 0
  for (let i = 0; i < 5; i = i + 1) {
    let inner = 0
    for (let j = 0; j < 7; j = j + 1) inner = inner + xs[(i + j) % 3]
    outer = outer + inner
    show('inner' + i, inner)
  }
  show('outer', outer)
}

// two sums in one loop, one switching and one staying int32
{
  const xs: any[] = [1, 0.5, 2]
  const ys: any[] = [3, 4, 5]
  let a = 0
  let b = 0
  for (let i = 0; i < 30; i = i + 1) {
    a = a + xs[i % 3]
    b = b + ys[i % 3]
  }
  show('two-a', a)
  show('two-b', b)
  console.log(Number.isInteger(b), (b | 0) === b)
}
