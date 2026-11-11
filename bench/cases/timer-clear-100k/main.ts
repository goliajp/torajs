// Arms n one-shot timers over delays of 1-4 ms, keeping each one, then
// clears every even-indexed timer before the loop runs: n insertions into
// the timer heap, n / 2 removals from its middle, and n / 2 callbacks. The
// last one to run prints the sum of the odd indices.
const n = parseInt(process.argv[2], 10)
let total = 0
let fired = 0

function fire(i: number): void {
  total = total + i
  fired = fired + 1
  if (fired === n / 2) {
    console.log(total)
  }
}

const timers: any[] = []
for (let i = 0; i < n; i = i + 1) {
  timers.push(setTimeout(fire, 1 + (i % 4), i))
}
for (let i = 0; i < n; i = i + 2) {
  clearTimeout(timers[i])
}
