// A runtime RangeError raised inside an async function that only
// `await`s and calls `then` with one argument: no handler can read
// the reason, so it reaches the unhandled-rejection reporter (stderr,
// not compared) and ends the process with 1. Everything before it
// prints as usual.
//
// exit-code: 1

function add1(v: number): number {
  return v + 1
}

async function digits(n: number): Promise<string> {
  await null
  return (1).toFixed(n)
}

async function run(n: number): Promise<number> {
  let total = 0
  for (let i = 0; i < 3; i = i + 1) {
    total = total + (await digits(i).then((s: string) => s.length).then(add1))
  }
  console.log(total)
  return (await digits(n)).length
}

const n = parseInt(process.argv.length > 9 ? process.argv[9] : "200", 10)
run(n).then(console.log)
console.log("started")
