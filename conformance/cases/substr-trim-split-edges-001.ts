// trimming split parts at the edges of the scan: whitespace separators,
// all-whitespace first and last parts, empty parts, a single part,
// non-ASCII whitespace and UTF-16 parents, both measured and kept

function lens(line: string, sep: string): string {
  let out = ''
  for (const p of line.split(sep)) {
    out = out + p.trim().length + '.'
  }
  return out
}

function lensIndexed(line: string): number {
  const parts = line.split(',')
  let total = 0
  for (let i = 0; i < parts.length; i = i + 1) {
    const t = parts[i].trim()
    total = total * 7 + t.length
  }
  return total
}

let last = ''
function kept(line: string, sep: string): string {
  const out: string[] = []
  for (const p of line.split(sep)) {
    const t = p.trim()
    last = t
    out.push('<' + t + '>')
  }
  return out.join('')
}

function keptIndexed(line: string): string {
  const parts = line.split(',')
  let out = ''
  for (let i = 0; i < parts.length; i = i + 1) {
    const t = parts[i].trim()
    last = t
    out = out + '[' + t + ']'
  }
  return out
}

const lines = [
  '',
  ' ',
  '   ',
  'x',
  '  x  ',
  ',',
  ' , ',
  ',,,',
  '  ,a,  ',
  '   , b , c ,   ',
  'a , b',
  ' \t\n a , b \r',
  '  , ',
  'a　, 　b　 ,　',
  '　,　',
  ' é , ü ,   ',
  ' 中 , x ,',
]

for (const line of lines) {
  console.log(JSON.stringify(line))
  console.log(lens(line, ','), lens(line, ' '), lens(line, '\t'), lens(line, ' '))
  console.log(lensIndexed(line))
  console.log(JSON.stringify(kept(line, ',')), JSON.stringify(last))
  console.log(JSON.stringify(kept(line, ' ')), JSON.stringify(kept(line, '\t')))
  console.log(JSON.stringify(kept(line, ' ')), JSON.stringify(keptIndexed(line)))
}

// parents built at run time, so not static literals
let built = ''
for (let i = 0; i < 5; i = i + 1) {
  built = built + ' \t' + i + (i % 2 === 0 ? '' : ' ') + ' ,'
}
console.log(lens(built, ','), lensIndexed(built), keptIndexed(built), JSON.stringify(last))
console.log(lens(built + '　', ','), keptIndexed(built + '　'), JSON.stringify(last))
console.log(lens(built, ' '), JSON.stringify(kept(built, ' ')))
