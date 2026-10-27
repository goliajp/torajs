// A function of one face read out of an array whose element admits
// `undefined`, through an unannotated binding, into a binding of
// another face: the call answers what the stored function returns.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
const arr: (F | undefined)[] = [fu]

const h = arr[0]
const g: G | undefined = h
console.log(g!(1))

for (const fh of arr) {
  const fg: G | undefined = fh
  console.log(fg!(2))
}

const [dh] = arr
const dg: G | undefined = dh
console.log(dg!(3))
