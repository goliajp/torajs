// array-any-int-sum-10m with a holey any[]: integers, null, undefined
// and holes. A hole and an explicit undefined both read as undefined
// and are skipped; null adds as 0.
const n = parseInt(process.argv[2], 10)
const pool = parseInt(process.argv[3], 10)
const arr: any[] = []
arr.length = pool
for (let j = 0; j < pool; j = j + 1) {
  if (j % 13 === 0) continue
  if (j % 5 === 0) arr[j] = null
  else if (j % 11 === 0) arr[j] = undefined
  else arr[j] = j
}
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const x = arr[i % pool]
  if (x !== undefined) total = total + x
}
console.log(total)
