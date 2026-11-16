// str-concat-ascii-100k at 10M iterations (steady state on every runtime).
// Pure ASCII concat: a literal prefix plus the one-character literal 'x',
// with no Number.toString in the loop; only the length of each result is read.
const prefix = '  Hello42 word  '
let total = 0
const n = parseInt(process.argv[2], 10)
for (let i = 0; i < n; i = i + 1) {
  const s = prefix + 'x'
  total = total + s.length
}
console.log(total)
