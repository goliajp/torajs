// A typed literal's `this`-reading method called off an `any` alias
// whose slots are a nullish number or boolean, spelled out or through
// an alias: the slot holds the argument as it is passed, a missing one
// as `undefined` (§10.2.1.4), a value of another kind keeps its kind.

type N = number | null
type ON = number

const lit = {
  tag: "t",
  optB(b?: boolean) { return [this.tag, typeof b, b === undefined, b ?? "none"] },
  nul(a: number | null) { return [this.tag, typeof a, a === null, a === undefined] },
  alias(a: N) { return [this.tag, typeof a, a === null, a === undefined] },
  optAlias(a?: ON) { return [this.tag, typeof a, a === undefined, a ?? -1] },
  two(a?: number, b?: boolean) { return [this.tag, typeof a, typeof b] },
}
const x: any = lit
console.log(x.optB(), x.optB(true), x.optB("s"))
console.log(x.nul(), x.nul(null), x.nul(3), x.nul("s"))
console.log(x.alias(), x.alias(null), x.alias(4))
console.log(x.optAlias(), x.optAlias(5), x.optAlias("s"))
console.log(x.two(), x.two(1))
console.log(x.two(1, false), x.two("a", 2))
