// Concats the loop around them never changes, only their length read:
// operands null, empty and long, a loop that never runs, a nested loop,
// an operand reassigned inside the loop, and two variable operands.
const tails: (string | null)[] = [null, '', 'xyz', 'a much longer tail than the prefix']
for (let k = 0; k < tails.length; k = k + 1) {
  const tail = tails[k]
  const head = tails[(k + 1) % tails.length]
  let a = 0
  for (let i = 0; i < 50; i = i + 1) {
    a = a + ('pre' + tail).length
  }
  let b = 0
  for (let i = 0; i < 50; i = i + 1) {
    b = b + (head + tail).length
  }
  let none = 0
  for (let i = 0; i < k - 10; i = i + 1) {
    none = none + (tail + '!').length
  }
  let nested = 0
  for (let i = 0; i < 5; i = i + 1) {
    for (let j = 0; j < 7; j = j + 1) {
      nested = nested + (head + '-').length
    }
  }
  console.log(k, a, b, none, nested)
}
let moving: string = 'ab'
let grown = 0
for (let i = 0; i < 6; i = i + 1) {
  grown = grown + (moving + 'x').length
  moving = moving + 'c'
}
console.log(grown, moving.length)
