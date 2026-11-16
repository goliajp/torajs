// each round builds a counter whose count lives in a binding the
// returned closure captures and writes, so every round allocates a
// capture box, shares it with the closure's env and releases both
function makeCounter(start: number, step: number): () => number {
  let c = start
  return (): number => {
    c = c + step
    return c
  }
}

const n = parseInt(process.argv[2], 10)
const step = parseInt(process.argv[3], 10)
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const inc = makeCounter(i, step)
  inc()
  total = total + inc()
}
console.log(total)
