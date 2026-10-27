// The bound test of `ring[i & 7] = v` over an 8-element literal folds
// away only while every length change in the loop lengthens the ring.
// A length write, a pop or a store past the literal's end keeps it.
function plain(n: number): number {
  const ring: number[] = [0, 0, 0, 0, 0, 0, 0, 0]
  let sum = 0
  for (let i = 0; i < n; i++) {
    ring[i & 7] = i
    sum += ring[(i + 3) & 7] + ring.length
  }
  return sum
}

function shrinks(n: number): number {
  const ring: number[] = [1, 2, 3, 4, 5, 6, 7, 8]
  let sum = 0
  for (let i = 0; i < n; i++) {
    ring[i & 7] = i
    if (i === 5) ring.length = 2
    sum += ring.length
  }
  return sum
}

function pops(n: number): number {
  const ring: number[] = [1, 2, 3, 4, 5, 6, 7, 8]
  let sum = 0
  for (let i = 0; i < n; i++) {
    ring[i & 7] = i
    if ((i & 3) === 3) ring.pop()
    sum += ring.length
  }
  return sum
}

function grows(n: number): number {
  const ring: number[] = [1, 2, 3, 4, 5, 6, 7, 8]
  let sum = 0
  for (let i = 0; i < n; i++) {
    ring[i & 15] = i
    sum += ring.length
  }
  return sum + ring[15]
}

console.log(plain(20))
console.log(shrinks(20))
console.log(pops(20))
console.log(grows(20))
