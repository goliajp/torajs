// promise-then-pending-100k with the loop inside an async function instead
// of the module body: the function's frame awaits the derived promise of
// `p.then(add1)` while `later`'s result is still pending, and the module
// awaits the function's result once at the end.
function add1(v: number): number { return v + 1 }

async function later(v: number): Promise<number> {
  await null
  return v
}

async function run(n: number): Promise<number> {
  let total = 0
  for (let i = 0; i < n; i = i + 1) {
    const p = later(i)
    total = total + (await p.then(add1))
  }
  return total
}

const n = parseInt(process.argv[2], 10)
console.log(await run(n))
