// An array whose `length` is made read-only stays extensible, yet an
// index at or past the end has no way to grow it (ECMA-262 §10.4.2.1
// step 1.f): strict code gets a TypeError, the array is unchanged, an
// index below the length still writes.
const nums: number[] = [1, 2, 3]
Object.defineProperty(nums, "length", { writable: false })
try {
  nums[3] = 4
  console.log("stored")
} catch (e) {
  console.log((e as Error).constructor.name)
}
nums[1] = 20
console.log(nums, nums.length, Object.isExtensible(nums))

const strs: string[] = ["a"]
Object.defineProperty(strs, "length", { writable: false })
let refused = 0
for (let i = 1; i < 100; i++) {
  try {
    strs[i] = "x"
  } catch (e) {
    refused++
  }
}
console.log(refused, strs)
