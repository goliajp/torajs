// immediate-chain-1m with the callback an arrow function made inside a
// function: it reads n and reads and writes total from the enclosing
// function's scope, and queues itself through its own captured binding.
// n turns of the event loop with one job each; the last prints the sum.
function chain(n: number): void {
  let total = 0
  const step = (i: number): void => {
    total = total + i
    if (i + 1 < n) {
      setImmediate(step, i + 1)
    } else {
      console.log(total)
    }
  }
  setImmediate(step, 0)
}

chain(parseInt(process.argv[2], 10))
