// Escaping twin of regex-wireback-minlit-10m: the same /x/ match on "x" per
// iteration, but the result reads m.index, m[0].length and m.input.length,
// so the match array and its index / input properties must be produced.
// The haystack comes from argv so the match cannot be folded at compile time.
const re = /x/
const s = process.argv[3]
let total = 0
const n = parseInt(process.argv[2], 10)
for (let i = 0; i < n; i = i + 1) {
  const m = s.match(re)
  if (m !== null) total = total + 1 + m.index + m[0].length + m.input.length
}
console.log(total)
