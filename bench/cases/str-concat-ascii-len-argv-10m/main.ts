// str-concat-ascii-10m with the right operand taken from argv: the same
// `prefix + tail` read only through `.length`, but the tail's length is
// known only at run time. The concat is loop-invariant.
const prefix = '  Hello42 word  '
const tail = process.argv[3]
let total = 0
const n = parseInt(process.argv[2], 10)
for (let i = 0; i < n; i = i + 1) {
  const s = prefix + tail
  total = total + s.length
}
console.log(total)
