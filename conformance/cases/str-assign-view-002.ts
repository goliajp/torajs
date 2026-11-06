// A trimmed field stored over a string slot, at every short length,
// across the 16-byte block boundary, over a cell another holder shares,
// and with the ASCII-ness of the new text decided by its source.

let last = ''
const lengths: number[] = []
const words: string[] = []
for (let n = 0; n <= 18; n = n + 1) {
  const line = ' ' + 'abcdefghijklmnopqrs'.slice(0, n) + ' ,' + String(n)
  for (const part of line.split(',')) {
    last = part.trim()
  }
  const head = line.split(',')[0]
  last = head.trim()
  lengths.push(last.length)
  words.push(last)
}
console.log(lengths.join(','))
console.log(words.join('|'))

// a cell another holder shares keeps its text
last = 'shared' + String(lengths.length)
const holder = [last]
for (const p of ' x , y '.split(',')) {
  last = p.trim()
}
console.log(holder[0], last)

// Latin-1 text that is not ASCII, then ASCII again, then wide
last = 'plain' + String(lengths.length)
last = ' café , z '.split(',')[0].trim()
console.log(last, last.toUpperCase(), last.length)
last = ' abc , z '.split(',')[0].trim()
console.log(last, last.toUpperCase())
last = ' über , z '.split(',')[0].trim()
console.log(last.toUpperCase(), last.charCodeAt(0))
last = ' 中 , z '.split(',')[0].trim()
console.log(last, last.length)
last = ' back , z '.split(',')[0].trim()
console.log(last, last.toUpperCase())

// an appended-to cell takes the store, then appends again
let acc = 'q'
for (let i = 0; i < 20; i = i + 1) acc += 'r'
for (const p of ' s , tt '.split(',')) {
  acc = p.trim()
}
acc += 'u'
console.log(acc, acc.length)

// the value compared and hashed after the store
const seen = new Set<string>()
for (const p of ' k , k , m , k '.split(',')) {
  last = p.trim()
  seen.add(last)
}
console.log([...seen].join(','), last === 'k', last === 'm')

// used as property keys and in a template after each store
const keyed: Record<string, number> = {}
const notes: string[] = []
for (const p of ' ka , kb , kc '.split(',')) {
  last = p.trim()
  keyed[last] = last.length
  notes.push(`<${last}>`)
}
console.log(Object.keys(keyed).join(','), JSON.stringify(keyed), notes.join(''))
