// An async generator's iterator made with an `any` argument and one
// made with a typed argument, held by one binding and by one local of
// another async generator: the parameter is seen as passed in each.

async function* g(n: number) {
  yield typeof n
  yield n
}
const s: any = "5"

async function* r() {
  let it = g(s)
  yield (await it.next()).value
  it = g(1)
  yield (await it.next()).value
  yield (await it.next()).value
}

async function main() {
  for await (const v of r()) console.log(v)
  let it = g(1)
  console.log((await it.next()).value)
  it = g(s)
  console.log((await it.next()).value, (await it.next()).value)
  const o = g(2)
  async function* viaBinding() {
    let it2 = g(s)
    yield (await it2.next()).value
    it2 = o
    yield (await it2.next()).value
  }
  for await (const v of viaBinding()) console.log(v)
}
main()
