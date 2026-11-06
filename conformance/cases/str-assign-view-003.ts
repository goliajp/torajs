// A string slot overwritten by a view while other holders still see its
// old cell: views of it, its own split fields, a borrowed argument,
// closures, collections, keys, a thrown value, a generator, a promise.
// Each of them keeps the old text.

let last = ''
let n = 0
for (let i = 0; i < 3; i = i + 1) n = n + 1

// a view of the slot's text held in a const
last = 'abcdef' + String(n)
const t1 = last.slice(1, 4)
last = ' zz , y '.split(',')[0].trim()
console.log('1', t1, last)

// a trimmed view of the slot held in a const
last = '  hello  ' + String(n)
const t2 = last.trim()
last = ' qq , y '.split(',')[0].trim()
console.log('2', t2, last)

// split of the slot's own text, overwritten inside the loop
last = ' a1 , b2 , c3 ' + String(n)
const got: string[] = []
for (const p of last.split(',')) {
  last = p.trim()
  got.push(last)
}
console.log('3', got.join('|'), last)

// the slot passed as an argument; the callee overwrites the slot
function f(s: string): string {
  last = ' ww , y '.split(',')[0].trim()
  return s + '!' + last
}
last = 'ab' + String(n)
console.log('4', f(last), last)

// captured by a closure that reads after the overwrite
last = 'cap' + String(n)
const old = last
const read = () => old
last = ' rr , y '.split(',')[0].trim()
console.log('5', read(), last)

// held by an any object, a map key, a concatenation
last = 'any' + String(n)
const box: any = { v: last }
last = ' ss , y '.split(',')[0].trim()
console.log('6', box.v, last)
const m = new Map<string, number>()
last = 'key' + String(n)
m.set(last, 1)
last = ' tt , y '.split(',')[0].trim()
console.log('7', [...m.keys()].join(','), m.get('key' + String(n)), last)
last = 'cc' + String(n)
const joined = last + '-'
last = ' uu , y '.split(',')[0].trim()
console.log('8', joined, last)

// split result and substring of the slot kept
last = 'p,q,' + String(n)
const kept = last.split(',')
last = ' vv , y '.split(',')[0].trim()
console.log('9', kept.join('|'), last)
last = 'xyzw' + String(n)
const sub = last.substring(1)
last = sub.trim()
console.log('10', sub, last)

// an object property, a returned value
last = 'prop' + String(n)
const o = { k: last }
last = ' oo , y '.split(',')[0].trim()
console.log('11', o.k, last)
function ident(s: string): string {
  return s
}
last = 'ret' + String(n)
const r = ident(last)
last = ' pp , y '.split(',')[0].trim()
console.log('12', r, last)

// a local slot: views of it held, then overwritten in a loop
function loc(line: string): string {
  let cur = '  start  ' + String(line.length)
  const head = cur.trim()
  const mid = cur.slice(2, 5)
  for (const p of line.split(',')) {
    cur = p.trim()
  }
  return head + ':' + mid + ':' + cur
}
console.log('13', loc(' p , q , r '))

// the old cell used as a property key before the overwrite
last = 'kx' + String(n)
const rec: Record<string, number> = {}
rec[last] = 7
const dyn: any = {}
dyn[last] = 8
last = ' ky , y '.split(',')[0].trim()
console.log('14', Object.keys(rec).join(','), JSON.stringify(dyn), rec['kx' + String(n)], last)

// in a Set and an any array
last = 'sx' + String(n)
const s = new Set<string>([last])
const arr: any[] = [last]
last = ' sy , y '.split(',')[0].trim()
console.log('15', [...s].join(','), s.has('sx' + String(n)), arr[0], last)

// thrown and caught
last = 'ex' + String(n)
let caught = ''
try {
  throw last
} catch (e) {
  last = ' ez , y '.split(',')[0].trim()
  caught = String(e)
}
console.log('16', caught, last)

// yielded by a generator that then overwrites the slot
function* gen(): Generator<string> {
  yield last
  last = ' gz , y '.split(',')[0].trim()
  yield last
}
last = 'gx' + String(n)
const ys: string[] = []
for (const v of gen()) ys.push(v)
console.log('17', ys.join('|'), last)

// a class field and a tuple
class Box {
  v: string
  constructor(v: string) {
    this.v = v
  }
}
last = 'cx' + String(n)
const b = new Box(last)
const tup: [string, number] = [last, 1]
last = ' cz , y '.split(',')[0].trim()
console.log('18', b.v, tup[0], last)

// a promise resolved with the old cell
last = 'px' + String(n)
const pr = Promise.resolve(last)
last = ' pz , y '.split(',')[0].trim()
pr.then((v) => console.log('19', v, last))
