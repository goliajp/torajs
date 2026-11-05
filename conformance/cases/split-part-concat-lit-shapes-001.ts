// the loop around the join: the parent rebound in the body, a view
// parent, an inner split of the same name, the same part joined twice,
// and the index-loop spelling
let line = 'one,two,three'
for (const p of line.split(',')) {
  line = 'changed'
  const s = p + '|'
  console.log(s, line)
}

for (const row of 'a:b,c:d'.split(',')) {
  for (const cell of row.split(':')) {
    const s = cell + '+'
    console.log(s, s.length)
  }
}

for (const p of 'outer1,outer2'.split(',')) {
  for (const p of 'in1;in2'.split(';')) {
    const s = p + '<'
    console.log(s)
  }
  const t = p + '>'
  console.log(t)
}

for (const p of 'dup,x'.split(',')) {
  const a = p + '-'
  const b = p + '-'
  const c = p + '-' + p + '-'
  console.log(a, b, c, a === b, a + b === c)
}

function rebuild(text: string): number {
  const parts = text.split(',')
  let total = 0
  for (let i = 0; i < parts.length; i = i + 1) {
    const s = parts[i] + '|'
    total = total + s.charCodeAt(0) + s.length
  }
  return total
}
console.log(rebuild('alpha,beta,gamma,delta,epsilon,zeta'), rebuild(''), rebuild(',,'))

let n = 0
for (const p of 'q,rr'.split(',')) {
  n = n + (p + 'z').length
  console.log(`${p + 'z'}`, (p + 'z').toUpperCase())
}
console.log(n)
