// A split part used as a computed key is read as a key when the object
// is built, so the part has to be written out on every iteration.
const argc = process.argv.length > 0 ? 1 : 2
function mk(): string {
  return ['a', 'b'.repeat(argc * 3), ' c' + 'c'.repeat(argc * 20) + ' ', 'dd', 'e'.repeat(argc * 9)].join(', ')
}
const anys: any[] = []
const keys: string[] = []
function f_normal(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    anys.push({ [p]: n })
  }
  return n
}
function f_early(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    const o = { [p]: 1 }
    keys.push(Object.keys(o)[0])
    if (n === 3) return n
  }
  return n
}
function f_break(line: string): number {
  let n = 0
  outer: for (const p of line.split(', ')) {
    n = n + 1
    anys.push({ [p + '!']: n, [p]: p.length })
    for (let i = 0; i < 2; i++) {
      if (n === 2) break outer
    }
  }
  return n
}
function f_measured(line: string): number {
  let n = 0
  for (const p of line.split(', ')) {
    n = n + 1
    anys.push({ ['x' + p.length]: 1 })
  }
  return n
}
const held = mk()
console.log(f_normal(held), f_normal(mk()))
console.log(f_early(held), f_early(mk()))
console.log(f_break(mk()), f_measured(mk()))
const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
console.log(fresh.length, keys.join('|'))
console.log(JSON.stringify(anys))
