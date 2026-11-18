// Escaping twin of str-concat-ascii-10m: the same `<head> + 'x'` read
// through `.length`, but the head alternates between two argv strings
// and every result is stored into a ring that outlives the loop, so
// each concat has to be built.
const n = parseInt(process.argv[2], 10)
const heads: string[] = [process.argv[3], process.argv[4]]
const ring: string[] = ['', '', '', '', '', '', '', '']
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const s = heads[i & 1] + 'x'
  ring[i & 7] = s
  total = total + s.length
}
console.log(total)
console.log(ring[(n - 1) & 7])
