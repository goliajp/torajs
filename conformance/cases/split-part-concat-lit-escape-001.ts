// the joined string outlives the iteration: pushed, carried to the
// next part, used as a Map key, returned
function firstJoined(line: string): string {
  for (const p of line.split(',')) {
    const s = p + ';'
    if (s.length > 2) {
      return s
    }
  }
  return 'none'
}

const kept: string[] = []
const counts = new Map<string, number>()
let prev = 'start'
let chain = ''
for (const p of 'red,green,blue,green,,red'.split(',')) {
  const s = p + '#'
  kept.push(s)
  counts.set(p + '=', (counts.get(p + '=') ?? 0) + 1)
  chain = chain + prev + '>'
  prev = s
}
console.log(kept.join(' '), kept.length)
console.log(Array.from(counts.entries()).map((e) => e[0] + e[1]).join(' '))
console.log(chain, prev)
console.log(firstJoined('a,bb,ccc'), firstJoined('a,b'))

const objs: { k: string }[] = []
for (const p of 'x,yz'.split(',')) {
  objs.push({ k: p + '.' })
}
console.log(JSON.stringify(objs))
