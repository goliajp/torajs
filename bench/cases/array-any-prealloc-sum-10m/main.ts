// array-any-double-sum-10m over an array preallocated with new Array(pool)
// and filled in place: every slot holds a double before the sum loop
// reads it, but the array was created with holes.
const n = parseInt(process.argv[2], 10)
const pool = parseInt(process.argv[3], 10)
const arr: any[] = new Array(pool)
for (let j = 0; j < pool; j = j + 1) arr[j] = j + 0.5
let total = 0
for (let i = 0; i < n; i = i + 1) {
  const x = arr[i % pool]
  total = total + x
}
console.log(total)
