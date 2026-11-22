// A string's or an array's length stays below 2^32, so sums,
// differences and small multiples of it are exact integers; a product
// that can leave 2^53 still rounds like a double before truncating.
const words: string[] = []
for (let i = 0; i < 40; i = i + 1) words.push('ab'.repeat(i % 7))
words.push('z'.repeat(70000))
const nums: number[] = []
let tail = 0
let codes = 0
let gaps = 0
let wide = 0
let sum = 0
let diff = 0
let inWin = 0
let outWin = 0
let rounds = 0
let sq = 0
for (let i = 0; i < words.length; i = i + 1) {
  const s = words[i]
  nums.push(i * 3)
  tail = tail + (s.length - 1)
  const c = s.charCodeAt(s.length - 1)
  if (c !== c) gaps = gaps + 1
  else codes = codes + c
  wide = (wide ^ ((s.length + 2147483648) | 0)) | 0
  sum = sum + (nums.length + s.length)
  diff = diff + (s.length - nums.length)
  inWin = (inWin ^ ((nums.length * 2097152) | 0)) | 0
  outWin = (outWin ^ ((nums.length * 1e9) | 0)) | 0
  rounds = (rounds ^ ((nums.length * 4503599627370497) | 0)) | 0
  const n = s.length
  sq = (sq ^ ((n * n) | 0)) | 0
}
const last = words[words.length - 1]
console.log(tail, codes, gaps, wide, sum, diff)
console.log(inWin, outWin, rounds, sq)
console.log(last.length + 2147483648, nums.length * 2097152, last.length - nums.length - 70000)
console.log(''.length - 1, [].length - 1, 'abc'.length * 3)
