// An `unhandledRejection` listener is handed the reason of a runtime
// raise in an async function; the reason is an Error instance even
// though the program neither catches nor names an error class.

async function digits(n: number): Promise<string> {
  await null
  return (1).toFixed(n)
}

process.on("unhandledRejection", (r: any) => {
  console.log(typeof r, r.name)
})
digits(200).then(console.log)
console.log("started")
