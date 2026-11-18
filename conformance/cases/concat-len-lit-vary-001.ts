// A literal joined with an operand that changes every iteration, only
// the result's length read; the operands include null and an empty
// string.
const tails: (string | null)[] = ['a', 'bcd', null, '', 'ef']
let total = 0
for (let i = 0; i < 1000; i = i + 1) {
  const s = '  Hello42 word  ' + tails[i % 5]
  total = total + s.length
  total = total + (tails[(i + 2) % 5] + 'x').length
}
console.log(total)
