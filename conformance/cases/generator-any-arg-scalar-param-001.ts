// An `any` argument into a generator's `number` / `boolean` parameter
// is bound as passed: the generator sees the string "5" and `null`,
// not 5 and `false`. The call runs the generator's all-`any` twin,
// directly, through `yield*` in another generator, and stored into a
// local of another generator, which then holds the twin's iterator.

function* g(n: number, b: boolean) {
  yield typeof n
  yield n + 1
  yield typeof b
  yield b
}
const s: any = "5"
const z: any = 0
const nul: any = null

for (const v of g(s, z)) console.log(v)
for (const v of g(4, true)) console.log(v)

function* outer() {
  yield* g(s, nul)
  yield* g(2, false)
}
for (const v of outer()) console.log(v)

function* viaLocal() {
  const it = g(s, z)
  for (const v of it) yield v
}
for (const v of viaLocal()) console.log(v)

function* typedLocal() {
  const it = g(3, true)
  for (const v of it) yield v
}
for (const v of typedLocal()) console.log(v)

function* h(n: number) {
  yield typeof n
}
function* reassigned() {
  let it = h(s)
  yield it.next().value
  it = h(1)
  yield it.next().value
}
for (const v of reassigned()) console.log(v)
