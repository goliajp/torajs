// Sibling of str-concat-ascii-len-escape-10m that reads each result's
// last character instead of its length, so a runtime that keeps the
// concat as a rope has to flatten it on every iteration.
const n = parseInt(process.argv[2], 10)
const heads: string[] = [process.argv[3], process.argv[4]]
const ring: string[] = ['', '', '', '', '', '', '', '']
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const s = heads[i & 1] + 'x'
  ring[i & 7] = s
  total = total + s.charCodeAt(s.length - 1)
}
console.log(total)
console.log(ring[(n - 1) & 7])
