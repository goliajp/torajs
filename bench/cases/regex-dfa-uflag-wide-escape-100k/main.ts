// regex-dfa-uflag-wide-100k with the matched text escaping: the sum of the
// match's UTF-16 code units depends on its contents, not only its length,
// so the match string has to be built. The letter run comes from argv.
const re = /\p{L}+/u
let total = 0
const n = parseInt(process.argv[2], 10)
const word = process.argv[3]
for (let i = 0; i < n; i = i + 1) {
  const s = '  ' + word + ' слово  ' + i.toString()
  const m = s.match(re)
  if (m !== null) {
    const w = m[0]
    for (let k = 0; k < w.length; k = k + 1) total = total + w.charCodeAt(k)
  }
}
console.log(total)
