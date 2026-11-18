// A literal joined with a variable: the variable may be null (it reads
// as "null"), empty or long, and only the result's length is read.
const tails: (string | null)[] = [null, '', 'a much longer tail than the prefix']
for (let k = 0; k < tails.length; k = k + 1) {
  const tail = tails[k]
  let total = 0
  for (let i = 0; i < 100; i = i + 1) {
    const s = 'pre' + tail
    total = total + s.length
  }
  let back = 0
  for (let i = 0; i < 100; i = i + 1) {
    back = back + (tail + 'post').length
  }
  console.log(k, total, back)
}
function lenOf(x: string): number {
  return ('<' + x).length + (x + '>').length
}
console.log(lenOf(''), lenOf('abc'), lenOf(process.argv.length > 99 ? 'z' : 'yy'))
