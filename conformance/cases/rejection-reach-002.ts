// A promise's `then` reached through a computed key hands the
// rejection handler the reason of a runtime raise. The program never
// names `then` as a member or `RangeError`, so the key alone has to
// keep the raise an Error instance.

async function digits(n: number): Promise<string> {
  await null
  return (1).toFixed(n)
}

const key = ["th", "en"].join("")
const p: any = digits(200)
p[key](undefined, (e: any) => console.log(typeof e, e.name, e.message))
