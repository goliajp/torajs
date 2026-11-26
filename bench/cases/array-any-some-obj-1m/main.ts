// any[] of object literals searched with some: the predicate receives
// each element as any and reads a field off it by name. Only the last
// element matches, so every element is visited.
function isNeg(e: any): boolean {
  return e.v < 0
}

const n = parseInt(process.argv[2], 10)
const xs: any[] = []
for (let i = 0; i < n - 1; i = i + 1) xs.push({ v: i % 100 })
xs.push({ v: -1 })
console.log(xs.some(isNeg), xs.length)
