// A value admitted through `undefined` on both sides keeps its own
// layout in the slot: a subclass instance into its base, an array into
// `any[]`, an object whose leading fields are the slot's own.
class A { x: number = 1 }
class B extends A { y: number = 2 }
const bs: (B | undefined)[] = [new B()]
const as2: (A | undefined)[] = bs
as2.push(new A())
console.log(as2.length, as2[0]!.x, as2[1]!.x)

const xs: (number[] | undefined)[] = [[1]]
const ys: (any[] | undefined)[] = xs
console.log(ys[0]![0])

const o: { a: number[] | undefined } = { a: [1, 2] }
const p: { a: any[] | undefined } = o
console.log(p.a![1], JSON.stringify(p))

const m: Map<string, number[] | undefined> = new Map()
m.set("a", [1])
const n: Map<string, any[] | undefined> = m
n.get("a")!.push("s")
console.log(n.get("a")!.length, n.get("a")![1])

const wide: { v: number, w: string } | undefined = { v: 2, w: "b" }
const narrow: { v: number } | undefined = wide
narrow!.v = 5
console.log(wide!.v, wide!.w, narrow!.v)
