// An out-of-range index read answers undefined; a closure that captured
// it, from a plain string or from a split part, still sees undefined.
const argc = process.argv.length > 0 ? 1 : 2
const s = 'q'.repeat(argc * 5)
const c = s[99]
const fromStr = () => c
const fns: (() => string | undefined)[] = []
function f(line: string, sep: string): number {
  let n = 0
  for (const p of line.split(sep)) {
    n = n + 1
    const u = p[40]
    const h = p[0]
    fns.push(() => u)
    fns.push(() => h)
  }
  return n
}
function g(line: string): number {
  let n = 0
  for (const p of line.split(',')) {
    n = n + 1
    const u = p[40]
    fns.push(() => u)
    if (n === 2) return n
  }
  return n
}
function h(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    const u = p[40]
    fns.push(() => u)
  }
  return n
}
const line = ['ab', 'c'.repeat(argc * 7), 'd'].join(',')
console.log(f(line, ','), g(line), h(['x', 'yy'].join(', ')))
const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
const v = fromStr()
console.log(typeof v, v === undefined, fresh.length)
for (const k of fns) {
  const r = k()
  console.log(typeof r, r === undefined, r)
}
