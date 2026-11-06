// A string slot overwritten by a substring view: the copy may land in
// the slot's old cell, so every other holder of that cell must keep
// seeing what it held.

let last = ''

function rowLen(line: string): number {
  const parts = line.split(',')
  let total = 0
  for (let i = 0; i < parts.length; i = i + 1) {
    const t = parts[i].trim()
    total = total + t.length
    last = t
  }
  return total
}

let total = 0
for (let i = 0; i < 3; i = i + 1) {
  total = total + rowLen('  alpha , beta , gamma , delta , epsilon , zeta  ')
}
console.log(total, '[' + last + ']')

// a holder taken before the overwrite keeps the old text
last = 'x' + String(total)
const keep = last
last = ' kept , other '.split(',')[0].trim()
console.log('[' + keep + '] [' + last + ']')

// stored in a collection, then overwritten
const seen: string[] = []
const counts = new Map<string, number>()
for (const f of ' a , bb , ccc '.split(',')) {
  last = f.trim()
  seen.push(last)
  counts.set(last, last.length)
}
console.log(seen.join('|'), [...counts.keys()].join('|'), '[' + last + ']')

// into `any`, and as the value of the assignment itself
const boxed: any = last
const assigned: any = (last = ' zz '.trim())
console.log(typeof boxed, boxed, typeof assigned, assigned, last)

// passed as an argument next to its own overwrite
function both(a: string, b: string): string {
  return a + '/' + b
}
last = 'q' + String(seen.length)
console.log(both(last, (last = ' r '.trim())), last)

// a view of the slot's own text
last = 'abcdef' + String(seen.length)
last = last.slice(2)
console.log(last)
last = '  padded  ' + String(seen.length)
last = last.trim()
console.log('[' + last + ']')

// a longer field, then a short one, then a wide one
last = '  ' + 'abcdefghij'.repeat(3) + '  '
last = last.split(',')[0].trim()
console.log(last.length, last)
last = ' s , t '.split(',')[1].trim()
console.log('[' + last + ']')
last = ' 中文 , ab '.split(',')[0].trim()
console.log(last, last.length)
last = ' ab , cd '.split(',')[1].trim()
console.log(last, last.length)

// the source is reassigned after the store
let src = ' one , two '
last = src.split(',')[1].trim()
src = 'changed'
console.log('[' + last + ']', src)

// an appended-to cell, overwritten, then appended to again
let acc = ''
for (let i = 0; i < 5; i = i + 1) acc += 'x'
acc = ' yy , zz '.split(',')[1].trim()
acc += '!'
console.log(acc)

// a local slot and a captured one
function local(line: string): string {
  let cur = 'start' + String(line.length)
  const before = cur
  for (const p of line.split(',')) {
    cur = p.trim()
  }
  return before + ':' + cur
}
console.log(local(' p , q , r '))

function captured(line: string): string {
  let cur = 'init' + String(line.length)
  const read = () => cur
  const first = read()
  for (const p of line.split(',')) {
    cur = p.trim()
  }
  return first + ':' + read()
}
console.log(captured(' m , n '))
