// A top-level array binding annotated with an element object type and
// initialized with `v as any` (`v: any`) holds the parsed array as is
// (§14.3.1.2): array methods called on it from a function body, an
// arrow, or after a reassignment read the elements by name.

interface Foo { v: number }

const text = JSON.stringify([{ v: 1 }, { v: 2 }, { v: 3 }])
const data: Foo[] = JSON.parse(text) as any
let held: Foo[] = JSON.parse(text) as any

function total(): number { return data.reduce((a, x) => a + x.v, 0) }
const scaled = (k: number): number => data.reduce((a, x) => a + x.v * k, 0)
function heldTotal(): number { return held.reduce((a, x) => a + x.v, 0) }
function swap(): void { held = JSON.parse('[{"v":10},{"v":20}]') as any }

console.log(total(), scaled(3), data.map((x) => x.v).join(','))
console.log(heldTotal())
swap()
console.log(heldTotal(), held.length)
held = [{ v: 7 }]
console.log(heldTotal())
