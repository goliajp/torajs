// `/\p{L}+/u` over a haystack past Latin-1, so the match walks UTF-16
// units: the same pattern and loop as regex-dfa-uflag-100k, whose
// haystack is Latin-1 and never reaches the wide walk.
const re = /\p{L}+/u
let total = 0
const n = parseInt(process.argv[2], 10)
for (let i = 0; i < n; i = i + 1) {
  const s = '  Grüße日本語42 слово  ' + i.toString()
  const m = s.match(re)
  if (m !== null) total = total + m[0].length
}
console.log(total)
