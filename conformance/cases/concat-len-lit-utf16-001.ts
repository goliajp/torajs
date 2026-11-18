// Literal lengths count UTF-16 code units: a non-Latin-1 literal, an
// astral character (two units), and a surrogate pair split across the
// two sides of the concat, which joins into one character.
const greek = 'αβγ'
const astral = '😀'
let total = 0
for (let i = 0; i < 100; i = i + 1) {
  total = total + (greek + 'x').length
  total = total + (astral + greek).length
  total = total + ('\uD83D' + '\uDE00').length
  total = total + ('é' + 'ab').length
}
console.log(total)
const pair = '\uD83D' + '\uDE00'
console.log(pair.length, pair === astral, pair.codePointAt(0))
const lone = '\uDE00' + 'x'
console.log(lone.length, lone.charCodeAt(0))
