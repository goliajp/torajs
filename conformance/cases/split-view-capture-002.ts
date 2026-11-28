// A closure made inside a split loop keeps the part it captured after
// the loop moved on, returned early or broke out, and after the frame
// that held the part is gone and its memory reused.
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
const fns: (() => string)[] = []
const objs: { f: () => string }[] = []
const suffixed: (() => string)[] = []
function f_normal(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    fns.push(() => p)
  }
  return n
}
function f_early(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    fns.push(function (): string {
      return p
    })
    if (n === 3) return n
  }
  return n
}
function f_break(line: string): number {
  let n = 0
  outer: for (const p of line.split(', ')) {
    n = n + 1
    const q = p
    fns.push(() => q)
    for (let i = 0; i < 2; i++) {
      if (n === 2) break outer
    }
  }
  return n
}
function f_shapes(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    objs.push({ f: () => p })
    suffixed.push(() => p + '!')
  }
  return n
}
function f_ret(line: string): () => string {
  for (const p of line.split(', ')) {
    if (p.length > 2) return () => p
  }
  return () => 'none'
}
function f_called_inloop(line: string): string {
  const out: string[] = []
  for (const p of line.split(', ')) {
    const g = () => p
    out.push(g())
  }
  return out.join('|')
}
function f_after_next(line: string): string {
  const out: string[] = []
  let prev: (() => string) | null = null
  for (const p of line.split(', ')) {
    if (prev !== null) out.push(prev())
    prev = () => p
  }
  if (prev !== null) out.push(prev())
  return out.join('|')
}
async function f_async(line: string): Promise<string> {
  const gs: (() => string)[] = []
  for (const p of line.split(', ')) {
    gs.push(() => p)
  }
  await null
  return gs.map((g) => g()).join('|')
}
const held = mk()
console.log(f_normal(held), f_normal(mk()))
console.log(f_early(held), f_early(mk()))
console.log(f_break(mk()), f_shapes(mk()))
const r = f_ret(mk())
console.log(f_called_inloop(mk()))
console.log(f_after_next(mk()))
const top: (() => string)[] = []
for (const p of mk().split(', ')) {
  top.push(() => p)
}
const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
console.log(clobber(40), fresh.length)
console.log('F', fns.map((f) => f()).join('|'))
console.log('O', objs.map((o) => o.f()).join('|'))
console.log('S', suffixed.map((g) => g()).join('|'))
console.log('R', r(), 'T', top.map((f) => f()).join('|'))
f_async(mk()).then((s) => console.log('A', s))
