// `any` sums whose total moves between int32 and double and back, read
// by identity: `===` against literals and against another sum, Object.is
// with -0, and a Map key, inside the loop and after it. A total that
// holds an integral value must compare equal however it got there.

function ident(label: string, v: any) {
  const m = new Map<any, string>()
  m.set(v, 'hit')
  console.log(
    label,
    String(v),
    v === 3,
    v === 3.0,
    v === -0,
    Object.is(v, -0),
    Object.is(v, 0),
    m.get(3) === 'hit',
    m.get(0) === 'hit',
  )
}

// int -> double -> int again: 1 + 0.5 + 1.5 = 3
function backToInt(xs: any[], trips: number): any {
  let total: any = 0
  let seen = 0
  for (let i = 0; i < trips; i = i + 1) {
    total = total + xs[i % xs.length]
    if (total === 3) seen = seen + 1
  }
  console.log('seen-3', seen)
  return total
}

ident('back-to-int', backToInt([1, 0.5, 1.5], 3))
ident('back-to-int-twice', backToInt([1, 0.5, 1.5, -3, 3], 5))
ident('still-double', backToInt([1, 0.5], 2))

// -0 in and out: -0 + -0 is -0, -0 + 0 is 0
function zeros(xs: any[], start: any, trips: number): any {
  let total: any = start
  for (let i = 0; i < trips; i = i + 1) {
    total = total + xs[i % xs.length]
  }
  return total
}

ident('neg-zero-stays', zeros([-0], -0, 4))
ident('neg-zero-meets-int', zeros([-0, 0], -0, 2))
ident('int-zero-meets-neg', zeros([-0], 0, 3))
ident('half-cancel-to-zero', zeros([0.5, -0.5], -0, 2))
ident('half-cancel-to-three', zeros([0.5, -0.5, 3], -0, 3))

// out of int32 range and back: the total passes 2^31 and returns to 3
function overflowBack(trips: number): any {
  let total: any = 0
  const xs: any[] = [2147483647, 1, -2147483645, 0]
  let hits = 0
  for (let i = 0; i < trips; i = i + 1) {
    total = total + xs[i % xs.length]
    if (total === 2147483648) hits = hits + 1
    if (total === 3) hits = hits + 10
  }
  console.log('overflow-hits', hits)
  return total
}

ident('overflow-back', overflowBack(4))
ident('underflow-back', zeros([-2147483648, -1, 2147483652], 0, 3))

// two sums reaching the same value by an int path and a double path
const a = zeros([1, 2], 0, 2)
const b = zeros([0.5, 2.5], 0, 2)
console.log('same-value', a === b, Object.is(a, b), String(a), String(b))
const c = zeros([2147483647, 1], 0, 2)
const d = zeros([2147483647.5, 0.5], 0, 2)
console.log('same-big', c === d, Object.is(c, d), String(c), String(d))
