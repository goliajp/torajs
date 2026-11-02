// A keyed read whose key is no array index walks on to
// Array.prototype; the getter found there keeps the array, and a call
// later in the same loop grows it and rewrites slot 0 through that
// reference. The loop's later reads see the new length and slots.
let kept: any = null
Object.defineProperty(Array.prototype, '1.5', {
  get() {
    kept = this
    return 0
  },
  configurable: true,
})
function grow() {
  if (kept === null) return
  for (let k = 0; k < 5; k = k + 1) kept.push(k)
  kept[0] = kept[0] + 100
}
const arr: any[] = []
for (let j = 0; j < 4; j = j + 1) arr.push(j + 0.5)
const keys = [1.5, 0, 0, 3, 0, 7, 0, 12]
let total = 0
for (let i = 0; i < keys.length; i = i + 1) {
  const x = arr[keys[i]]
  total = total + (x === undefined ? 1000 : x)
  grow()
}
console.log(total, arr.length, arr[0])
