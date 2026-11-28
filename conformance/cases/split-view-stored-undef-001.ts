// an out-of-range string index read stored into a literal member, a member
// declared any, a literal typed any and a class field declared any: each
// store keeps undefined
class B {
  v: any = 0
}
const s = ['ab', 'cd'].join('')
function f(i: number): string {
  const c = s[i]
  const o = { k: c }
  const a: { v: any } = { v: c }
  const d: any = { k: c }
  const b = new B()
  b.v = c
  return [typeof o.k, o.k === undefined, typeof a.v, a.v === undefined, typeof d.k, d.k === undefined, typeof b.v, b.v === undefined, JSON.stringify(d), JSON.stringify(b)].join(' ')
}
console.log(f(99))
console.log(f(1))
