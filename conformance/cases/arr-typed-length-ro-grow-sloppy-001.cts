// The sloppy twin of arr-typed-length-ro-grow-001: a refused [[Set]] is
// dropped (§13.15.2 PutValue), the assignment still yields its value.
const nums: number[] = [1, 2, 3]
Object.defineProperty(nums, "length", { writable: false })
const r = (nums[3] = 4)
nums[0] = 10
console.log(r, nums, nums.length)
const objs: { v: number }[] = [{ v: 1 }]
Object.defineProperty(objs, "length", { writable: false })
let n = 0
for (let i = 0; i < 100000; i++) {
  objs[1 + (i % 3)] = { v: i }
  n++
}
console.log(n, objs.length, objs[0].v)
