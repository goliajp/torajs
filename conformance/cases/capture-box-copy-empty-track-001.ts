// A `for (let …)` head binding that only a closure in the body
// captures, written by the update: every iteration gets a box of its
// own holding a number. A test that fails before the first iteration,
// or a `break`, leaves the loop with no box or with the iteration's.

function sweep(n: number): number {
  const fs: (() => number)[] = [];
  for (let i = 0; i < n; i++) {
    fs.push(() => i * 10);
  }
  let total = 0;
  for (const f of fs) total += f();
  return total;
}

function stop(n: number, at: number): number {
  let seen = 0;
  for (let i = 0; i < n; i++) {
    const g = () => i;
    if (g() === at) break;
    seen++;
  }
  return seen;
}

const zero = Date.now() < 0 ? 1 : 0;
console.log(sweep(zero), stop(zero, 1));
console.log(sweep(3), stop(5, 2));
console.log(sweep(100000), stop(100000, 99999));
