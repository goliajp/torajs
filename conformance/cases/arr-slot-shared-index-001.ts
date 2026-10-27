// Element reads and writes that share one slot index: a read-modify-
// write of the same slot (load and store from one computed index, the
// store behind a branch), compound assignment, and index expressions
// that step the index variable after the slot is chosen, where the
// store must land in the slot picked before the step.

function rmw(xs: number[], n: number): number {
  for (let i = 0; i < n; i++) {
    const j = i & 7
    if (xs[j] !== -1) xs[j] = xs[j] * 3 + i
  }
  let h = 0
  for (let i = 0; i < xs.length; i++) h = (h * 31 + xs[i]) % 1000003
  return h
}

function compound(xs: number[]): string {
  for (let i = 0; i < xs.length; i++) xs[i] += i
  for (let i = xs.length - 1; i > 0; i--) xs[i] -= xs[i - 1]
  return xs.join(',')
}

function stepped(xs: number[]): string {
  let i = 0
  xs[i] = 7 + i++
  let j = 2
  xs[j] = xs[j++] + 100
  let k = 4
  xs[k] += k++
  let m = 6
  xs[m++] = m * 10
  return xs.join(',') + ' ' + i + ' ' + j + ' ' + k + ' ' + m
}

function ints(n: number): number {
  const ys: number[] = []
  for (let i = 0; i < 16; i++) ys.push(i)
  let s = 0
  for (let r = 0; r < n; r++) {
    const t = r & 15
    if (ys[t] < 1000000) ys[t] = ys[t] + t
    s = s + ys[t]
  }
  return s
}

console.log(rmw([1, 2, 3, 4, 5, 6, 7, 8], 40))
console.log(compound([5, 1, 4, 1, 5, 9, 2, 6]))
console.log(stepped([0, 1, 2, 3, 4, 5, 6, 7, 8]))
console.log(ints(1000))
