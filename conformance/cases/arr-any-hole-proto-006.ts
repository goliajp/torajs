// One read site sees a hole as undefined, then the prototype's index
// once one is written, then undefined again after the prototype's
// length is reset.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 6
for (let j = 0; j < 6; j = j + 2) a[j] = j
const out: string[] = []
for (let r = 0; r < 3; r = r + 1) {
  if (r === 1) (Array.prototype as any)[5] = "five"
  if (r === 2) (Array.prototype as any).length = 0
  let s = ""
  for (let i = 0; i < 6; i = i + 1) s += String(rd(a, i)) + " "
  out.push(s)
}
console.log(out.join("|"))
