// A hole of an any[] reads undefined while no prototype holds an index
// property, through the element read and through the callback lanes.
function holey(n: number): any[] {
  const a: any[] = []
  a.length = n
  for (let j = 0; j < n; j = j + 1) if (j % 3 !== 1) a[j] = j % 2 === 0 ? j : null
  return a
}
function rd(a: any[], i: number): any {
  return a[i]
}
const a = holey(9)
let s = ""
for (let i = 0; i < a.length; i = i + 1) s += String(rd(a, i)) + ","
console.log(s)
console.log(a[1], typeof a[4], a[7] === undefined, 1 in a)
console.log(a.find((x: any, i: number) => i === 4), a.findIndex((x: any) => x === undefined))
let t = 0
for (let i = 0; i < 90; i = i + 1) {
  const x = a[i % 9]
  if (x !== undefined) t = t + x
}
console.log(t)
