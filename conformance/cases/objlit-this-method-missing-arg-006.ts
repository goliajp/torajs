// A typed literal's `this`-reading method called off an `any` alias
// with a missing argument binds that parameter as `undefined`
// (§10.2.1.4): a bigint, a Date, a Map, a Set, a RegExp, a Promise
// and a symbol slot hold it as passed, and a passed value keeps its
// own kind.

const lit = {
  tag: "t",
  big(n: bigint) { return [this.tag, typeof n, n === undefined, String(n)] },
  date(d: Date) { return [this.tag, typeof d, d === undefined, d instanceof Date] },
  map(m: Map<string, number>) { return [this.tag, typeof m, m === undefined, m instanceof Map] },
  set(s: Set<number>) { return [this.tag, typeof s, s === undefined] },
  re(r: RegExp) { return [this.tag, typeof r, r === undefined] },
  pr(p: Promise<number>) { return [this.tag, typeof p, p === undefined] },
  sym(s: symbol) { return [this.tag, typeof s, s === undefined] },
}
const x: any = lit
console.log(x.big(), x.big(5n))
console.log(x.date(), x.date(new Date(0)))
console.log(x.map(), x.map(new Map([["a", 1]])))
console.log(x.set(), x.set(new Set([1])))
console.log(x.re(), x.re(/a/))
console.log(x.sym(), x.sym(Symbol("q")))
console.log(x.pr(), x.pr(7))
console.log(x.big("s"), x.date(0))
