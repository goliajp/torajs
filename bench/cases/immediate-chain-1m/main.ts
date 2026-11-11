// A chain of n immediates, each queueing the next with its index as the
// argument: n turns of the event loop with one job each and no time spent
// waiting. The last one prints the sum of the indices.
const n = parseInt(process.argv[2], 10)
let total = 0

function step(i: number): void {
  total = total + i
  if (i + 1 < n) {
    setImmediate(step, i + 1)
  } else {
    console.log(total)
  }
}

setImmediate(step, 0)
