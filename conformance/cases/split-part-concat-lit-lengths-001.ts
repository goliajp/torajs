// a split part joined to a short literal: every part length around
// the copy tiers and the 64-unit frame bound, with literals of one,
// eight and nine units and a non-ASCII Latin-1 one
function part(n: number): string {
  let s = ''
  for (let i = 0; i < n; i = i + 1) {
    s = s + String.fromCharCode(97 + (i % 26))
  }
  return s
}

const lens = [0, 1, 2, 3, 8, 16, 33, 62, 63, 64, 65, 70]
const pieces: string[] = []
for (let i = 0; i < lens.length; i = i + 1) {
  pieces.push(part(lens[i]))
}
const line = pieces.join(',')

let sum = 0
for (const p of line.split(',')) {
  const a = p + '|'
  const b = p + '12345678'
  const c = p + '123456789'
  const d = p + 'é'
  console.log(a.length, b.length, c.length, d.length, a.charCodeAt(a.length - 1), d.charCodeAt(d.length - 1))
  console.log(a.slice(-3), b.slice(-10), c.slice(-11), d.slice(-2))
  sum = sum + a.length + b.length + c.length + d.length
}
console.log(sum)

// the literal mark: an ASCII part with a non-ASCII literal, then compared
for (const p of 'x,yy,'.split(',')) {
  const e = p + 'ÿ'
  console.log(e === p + 'ÿ', e.length, e.charCodeAt(e.length - 1), JSON.stringify(e))
}
