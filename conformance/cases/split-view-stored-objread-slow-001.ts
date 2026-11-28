// a split loop's part stored as a literal read back before it is dropped, then read after the loop has
// moved on, the loop has exited early or broken out of an outer label,
// and the freed blocks have been reused
const argc = process.argv.length > 0 ? 1 : 2
function mk(): string {
  return ['a', 'b'.repeat(argc * 3), ' c' + 'c'.repeat(argc * 20) + ' ', 'dd', 'e'.repeat(argc * 9)].join(', ')
}
function clobber(d: number): number {
  const a = [d, d + 1, d + 2, d + 3, d + 4, d + 5, d + 6, d + 7]
  let s = 0
  for (let i = 0; i < a.length; i++) s = s + a[i]
  return d > 0 ? clobber(d - 1) + s : s
}
class K {
  k: string
  constructor(k: string) {
    this.k = k
  }
}
class B {
  v: any = 0
}
let g = 'g0'
function store(s: string): void {
  stored.push(s)
}
const stored: string[] = []
const keep: { k: string }[] = []
const lens: number[] = []
const cps: string[] = []
function f_normal(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    const o = { k: p }
    lens.push(o.k.length)
    cps.push(o.k + '!')
  }
  return n
}
function f_early(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    const o = { k: p }
    lens.push(o.k.length)
    cps.push(o.k + '!')
    if (n === 3) return n
  }
  return n
}
function f_break(line: string): number {
  let n = 0
  outer: for (let r = 0; r < 2; r++) {
    for (const p of line.split(', ')) {
      n = n + 1
      const o = { k: p }
    lens.push(o.k.length)
    cps.push(o.k + '!')
      if (n === 2) break outer
    }
  }
  return n
}
const held = mk()
console.log(f_normal(held), f_normal(mk()))
console.log('N', lens.join(','), cps.join('|'))
console.log(f_early(held), f_early(mk()))
console.log('R', lens.join(','), cps.join('|'))
console.log(f_break(held), f_break(mk()))

const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
console.log(clobber(40), fresh.length)
console.log('E', lens.join(','), cps.join('|'))
