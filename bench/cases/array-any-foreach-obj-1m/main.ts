// any[] of object literals walked with forEach: the callback receives
// each element as any and reads a field off it by name.
const n = parseInt(process.argv[2], 10)
const xs: any[] = []
for (let i = 0; i < n; i = i + 1) xs.push({ v: i % 100 })
let total = 0
xs.forEach((e: any) => {
  total = total + e.v
})
console.log(total, xs.length)
