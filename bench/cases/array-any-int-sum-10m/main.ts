// array-any-double-sum-10m with integer elements: the any accumulator
// and every element read stay integers, so the int arm of `total + x`
// runs every time.
const n = parseInt(process.argv[2], 10)
const pool = parseInt(process.argv[3], 10)
const arr: any[] = []
for (let j = 0; j < pool; j = j + 1) arr.push(j)
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const x = arr[i % pool]
  total = total + x
}
console.log(total)
