// A string slot read earlier in an expression, then overwritten by a
// view later in the same expression: the earlier operand keeps the old
// text. Each shape runs over a module global and a function local, with
// a short view and a split field's view.

let n = 0
for (let i = 0; i < 3; i = i + 1) n = n + 1

let last = ''
const parts: string[] = ' r1 , s2 '.split(',')

function both(a: string, b: string): string {
  return a + '/' + b
}

// operators and a template over the global
last = 'q' + String(n)
console.log('g+', last + (last = ' r '.trim()))
last = 'q' + String(n)
console.log('g+f', last + (last = parts[0].trim()))
last = 'q' + String(n)
console.log('g`', `${last}-${(last = ' r '.trim())}`)
last = 'q' + String(n)
console.log('g===', last === (last = ' q3 '.trim()), last)
last = 'q' + String(n)
console.log('g!==', last !== (last = parts[1].trim()), last)
last = 'q' + String(n)
console.log('g<', last < (last = ' a '.trim()), last)

// arguments, array and object literals over the global
last = 'q' + String(n)
console.log('gcall', both(last, (last = ' r '.trim())))
last = 'q' + String(n)
console.log('garr', [last, (last = parts[0].trim())].join('|'))
last = 'q' + String(n)
const go = { a: last, b: (last = ' r '.trim()) }
console.log('gobj', go.a, go.b)

// the same shapes over a local
function local(s: string): void {
  let cur = s + '1'
  console.log('l+', cur + (cur = ' r '.trim()))
  cur = s + '1'
  console.log('l+f', cur + (cur = parts[0].trim()))
  cur = s + '1'
  console.log('l`', `${cur}-${(cur = ' r '.trim())}`)
  cur = s + '1'
  console.log('l===', cur === (cur = ' q1 '.trim()), cur)
  cur = s + '1'
  console.log('l!==', cur !== (cur = parts[1].trim()), cur)
  cur = s + '1'
  console.log('lcall', both(cur, (cur = ' r '.trim())))
  cur = s + '1'
  console.log('lcallf', both(cur, (cur = parts[1].trim())))
  cur = s + '1'
  console.log('larr', [cur, (cur = ' r '.trim())].join('|'))
  cur = s + '1'
  const o = { a: cur, b: (cur = parts[0].trim()) }
  console.log('lobj', o.a, o.b)
}
local('q')

function g(s: string): string {
  let cur = s + '1'
  return both(cur, (cur = ' r '.trim()))
}
console.log('ret', g('q'))

// statement position still overwrites in a loop
let acc = ''
for (const p of ' a , bb , ccc '.split(',')) {
  last = p.trim()
  acc = acc + last + ';'
}
console.log('loop', acc, last)
