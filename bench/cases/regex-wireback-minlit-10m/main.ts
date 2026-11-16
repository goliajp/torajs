// Trivial pattern `/x/` against the literal haystack `"x"`; the iteration count comes from argv.
// The result is only null-tested, so tr answers the match with an inline
// byte search and never builds the match array or writes back its index
// and input; this case reads the cost of a null-tested match, not of the
// write-back. regex-wireback-minlit-escape-10m reads m.index, m[0].length
// and m.input.length, so there the write-back has to happen.
const re = /x/
let total = 0
const n = parseInt(process.argv[2], 10)
for (let i = 0; i < n; i = i + 1) {
  const m = 'x'.match(re)
  if (m !== null) total = total + 1
}
console.log(total)
