// fresh views and kept views through every store, read after the source and the freed blocks are gone
const argc = process.argv.length > 0 ? 1 : 2
function mk(): string {
  return ['a', 'b'.repeat(argc * 3), ' c' + 'c'.repeat(argc * 20) + ' ', 'dd', 'e'.repeat(argc * 9)].join(',')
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
const anys: any[] = []
const kb: B[] = []
function f(line: string): number {
  const c = line[1]
  keep.push({ k: c })
  keep.push({ k: `${c}` })
  keep.push({ k: c ?? 'x' })
  keep.push({ k: line.length % 2 ? c : line[3] })
  anys.push({ k: c, j: line.slice(1, 4) })
  const b = new B()
  b.v = line.slice(0, 3)
  kb.push(b)
  return line.length
}
const held = mk()
console.log(f(held), f(mk()))

const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
console.log(clobber(40), fresh.length)
console.log('E', JSON.stringify(keep), JSON.stringify(anys), JSON.stringify(kb))
