// A function read out of an array whose element admits `undefined`
// lands in an unannotated binding; a `const` annotated with the same
// function type then takes it and calls it.
type F = (x: number) => number
const fu: F | undefined = (x) => x + 1
const arr: (F | undefined)[] = [fu, undefined]

const h = arr[0]
const g: F | undefined = h
console.log(g!(1))

let lh = arr[0]
const lg: F | undefined = lh
if (lg) console.log(lg(2))

const nh = arr[0]!
const ng: F = nh
console.log(ng(3))

const bh = arr[0]
const bg: F = bh!
console.log(bg(4))

for (const fh of arr) {
  const fg: F | undefined = fh
  console.log(fg === undefined ? "none" : fg(5))
}

const [dh] = arr
const dg: F | undefined = dh
console.log(dg!(6))

function inner() {
  const ih = arr[0]
  const ig: F | undefined = ih
  return ig!(7)
}
console.log(inner())
