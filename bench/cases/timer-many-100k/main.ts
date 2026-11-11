// Arms n one-shot timers whose delays spread over 1-4 ms, each handed its
// index as the argument after the delay, then lets the loop run them all:
// n insertions into the timer heap by (expiry, arming order), n removals,
// one callback each. The last one to run prints the sum of the indices.
const n = parseInt(process.argv[2], 10)
let total = 0
let fired = 0

function fire(i: number): void {
  total = total + i
  fired = fired + 1
  if (fired === n) {
    console.log(total)
  }
}

for (let i = 0; i < n; i = i + 1) {
  setTimeout(fire, 1 + ((i * 7919) % 4), i)
}
