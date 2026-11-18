// A short literal appended to a string and stored straight into a
// string array slot: the slot's old cell is reused when nothing else
// holds it. Holders kept across the overwrite, an old cell that is the
// operand, and strings allocated right after each store keep their text.

const n = process.argv.length + 38
const heads: string[] = [process.argv.length > 99 ? 'never' : 'ab', 'cde']

function show(label: string, xs: string[], count: number) {
  let line = label
  for (let k = 0; k < count; k = k + 1) line = line + ' ' + xs[k]
  console.log(line)
}

// the plain overwrite, with a same-size string made after each store
const ring: string[] = ['', '', '', '', '', '', '', '']
const after: string[] = ['', '']
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const s = heads[i & 1] + 'x'
  ring[i & 7] = s
  total = total + s.length
  after[i & 1] = heads[(i + 1) & 1] + 'y'
}
console.log(total)
show('ring', ring, 8)
show('after', after, 2)

// a holder taken before the overwrite keeps the old text
const held: string[] = ['h0', 'h1', 'h2', 'h3']
const kept: string[] = ['', '', '', '']
for (let i = 0; i < n; i = i + 1) {
  kept[i & 3] = held[i & 3]
  // the text in a slot changes every four stores, so a holder shows
  // whether its cell was written over
  const s = heads[(i >> 2) & 1] + 'z'
  held[i & 3] = s
  total = total + s.length
}
console.log(total)
show('held', held, 4)
show('kept', kept, 4)

// the old cell is the operand
const self: string[] = ['a', 'b', 'c', 'd']
for (let i = 0; i < 12; i = i + 1) {
  const s = self[i & 3] + '.'
  self[i & 3] = s
  total = total + s.length
}
console.log(total)
show('self', self, 4)

// past the smallest block, and a cell an append grew
const words: string[] = ['', '', '', '']
let grow = 'q'
for (let i = 0; i < n; i = i + 1) {
  grow = grow + 'r'
  const s = grow + '!'
  words[i & 3] = s
  total = total + s.length
}
console.log(total, words[0].length, words[1].length, words[2].length, words[3].length)

// wide text over Latin-1 cells and back
const wide: string[] = ['中文', 'ab', '', '']
const bases: string[] = ['ab', '中']
for (let i = 0; i < n; i = i + 1) {
  const s = bases[i & 1] + 'é'
  wide[i & 3] = s
  total = total + s.length
}
console.log(total)
show('wide', wide, 4)

// a frozen array keeps its slots
const frozen: string[] = ['f0', 'f1']
Object.freeze(frozen)
for (let i = 0; i < 4; i = i + 1) {
  const s = heads[i & 1] + 'w'
  try {
    frozen[i & 1] = s
  } catch (e) {
    total = total + 1
  }
  total = total + s.length
}
console.log(total)
show('frozen', frozen, 2)
