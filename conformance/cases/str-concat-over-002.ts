// Two strings joined and stored straight into a string array slot: the
// slot's old cell is reused when nothing else holds it. Holders, an old
// cell that is either operand, and later allocations keep their text.

const n = process.argv.length + 38
const prefix = process.argv.length > 99 ? 'never' : '  Hello42 word  '
const tails: string[] = ['ab', 'cde']

function show(label: string, xs: string[], count: number) {
  let line = label
  for (let k = 0; k < count; k = k + 1) line = line + ' [' + xs[k] + ']'
  console.log(line)
}

const ring: string[] = ['', '', '', '', '', '', '', '']
const after: string[] = ['', '']
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const s = prefix + tails[i & 1]
  ring[i & 7] = s
  total = total + s.charCodeAt(i & 15)
  after[i & 1] = tails[(i + 1) & 1] + prefix
}
console.log(total)
show('ring', ring, 8)
show('after', after, 2)

const held: string[] = ['h0', 'h1', 'h2', 'h3']
const kept: string[] = ['', '', '', '']
for (let i = 0; i < n; i = i + 1) {
  kept[i & 3] = held[i & 3]
  const s = tails[(i >> 2) & 1] + tails[(i + 1) & 1]
  held[i & 3] = s
  total = total + s.length
}
console.log(total)
show('held', held, 4)
show('kept', kept, 4)

const pair: string[] = ['x', 'y']
for (let i = 0; i < 6; i = i + 1) {
  const s = pair[i & 1] + pair[(i + 1) & 1]
  pair[i & 1] = s
  total = total + s.length
}
console.log(total)
show('pair', pair, 2)

const right: string[] = ['r', 'r']
for (let i = 0; i < 6; i = i + 1) {
  const s = tails[i & 1] + right[0]
  right[0] = s
  total = total + s.length
}
console.log(total, right[0], right[0].length)
