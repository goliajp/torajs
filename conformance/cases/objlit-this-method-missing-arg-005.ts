// A typed literal's `this`-reading method called off an `any` alias
// with a missing argument binds that parameter as `undefined`
// (§10.2.1.4), whatever its annotation says: an optional slot, a
// literal type, a union. A passed value keeps its own kind: a string
// handed to an optional array slot stays a string.

const lit = {
  tag: "t",
  opt(a?: number) { return [this.tag, typeof a, a === undefined, a ?? -1] },
  optStr(s?: string) { return [this.tag, typeof s, s === undefined ? "none" : s.length] },
  lit(k: "on" | "off") { return [this.tag, typeof k, k === undefined, String(k)] },
  one(k: 7) { return [this.tag, typeof k, String(k)] },
  uni(v: number | string) { return [this.tag, typeof v, String(v)] },
  uniArr(v: string | number[]) { return [this.tag, typeof v, v === undefined] },
  narrow(v: number | string) { return [this.tag, typeof v === "string" ? v.length : v + 1] },
  optSum(a: number, b?: number) { return [this.tag, b === undefined ? a : a + b] },
  oa(a?: number[]) { return [this.tag, typeof a, a === undefined] },
  sa(a: string[] | undefined) { return [this.tag, typeof a, a === undefined] },
  litSw(k: "a" | "b") { switch (k) { case "a": return [this.tag, 1]; case "b": return [this.tag, 2] } return [this.tag, 0] },
}
const x: any = lit
console.log(x.opt(), x.opt(3))
console.log(x.optStr(), x.optStr("abc"))
console.log(x.lit(), x.lit("on"))
console.log(x.one(), x.one(7))
console.log(x.uni(), x.uni(2), x.uni("s"))
console.log(x.uniArr(), x.uniArr([1]))
console.log(x.narrow(), x.narrow("abc"), x.narrow(4))
console.log(x.optSum(1), x.optSum(1, 2))
console.log(x.litSw(), x.litSw("b"))
console.log(x.oa(), x.oa("s"), x.oa([1]))
console.log(x.sa(), x.sa("s"), x.sa(["q"]))
