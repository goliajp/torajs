// The length of a concat of two literals, read and dropped, is the
// sum of the two literals' lengths: inside a loop, with an empty side,
// with a long side, through a call, and down a chain of three.
const prefix = '  Hello42 word  '
const long = 'a literal well past the eight bytes of a short one'
const n = 1000
let total = 0
let empty = 0
let wide = 0
let chain = 0
for (let i = 0; i < n; i = i + 1) {
  const s = prefix + 'x'
  total = total + s.length
  empty = empty + (prefix + '').length + ('' + '').length
  wide = wide + (long + prefix).length
  chain = chain + (prefix + 'x' + 'yz').length
}
console.log(total, empty, wide, chain)
function measured(): number {
  return ('ab' + 'cde').length
}
let calls = 0
for (let i = 0; i < 10; i = i + 1) {
  calls = calls + measured()
}
console.log(calls)
// a cell set from a literal on one path and to null on another is not
// a literal
let picked: string | null = 'abc'
if (process.argv.length > 99) {
  picked = null
}
let joined = 0
for (let i = 0; i < 3; i = i + 1) {
  joined = joined + (picked + 'x').length
}
console.log(joined)
let other = 'abc'
if (process.argv.length < 99) {
  other = 'de'
}
console.log((other + 'x').length, (prefix + other).length)
