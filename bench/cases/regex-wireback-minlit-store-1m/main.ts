// each match object is returned out of find(), stored into a 1024-slot table,
// and its index, [0] and input are read later by sum() in a separate loop
const re = /x/

function find(s: string): RegExpMatchArray | null {
  return s.match(re)
}

function sum(table: (RegExpMatchArray | null)[], count: number): number {
  let t = 0
  for (let j = 0; j < count; j = j + 1) {
    const m = table[j]
    if (m !== null) t = t + m.index + m[0].length + m.input.length
  }
  return t
}

const n = parseInt(process.argv[2], 10)
const s = process.argv[3]
const table: (RegExpMatchArray | null)[] = []
for (let i = 0; i < 1024; i = i + 1) table.push(null)

let total = 0
for (let i = 0; i < n; i = i + 1) {
  table[i & 1023] = find(s)
  if ((i & 1023) === 1023) total = total + sum(table, 1024)
}
total = total + sum(table, n & 1023)
console.log(total)
