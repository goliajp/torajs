// timer-many-100k with the callback an arrow function made inside a
// function: every timer runs the same closure, which reads n and reads and
// writes total and fired in the enclosing function's scope. n one-shot
// timers over 1-4 ms, each handed its index; the last to run prints the sum.
function arm(n: number): void {
  let total = 0
  let fired = 0
  const fire = (i: number): void => {
    total = total + i
    fired = fired + 1
    if (fired === n) {
      console.log(total)
    }
  }
  for (let i = 0; i < n; i = i + 1) {
    setTimeout(fire, 1 + ((i * 7919) % 4), i)
  }
}

arm(parseInt(process.argv[2], 10))
