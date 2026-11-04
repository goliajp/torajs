// An element of a typed array whose alias escaped into the `any` world
// is passed to a generator's `number` parameter: the generator sees
// the string it holds, as passed, directly and through `yield*`.

const d: number[] = [1, 2, 3]
const x: any = d
x[1] = "s"

function* g(n: number) {
  yield typeof n
  yield n + 1
}
for (const v of g(d[1])) console.log(v)
for (const v of g(d[0])) console.log(v)

function* outer() {
  yield* g(d[1])
  yield* g(d[2])
}
for (const v of outer()) console.log(v)
