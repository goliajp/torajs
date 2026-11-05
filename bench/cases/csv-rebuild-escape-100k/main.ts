function rebuild(line: string): number {
  const parts = line.split(',')
  const out: string[] = []
  for (let i = 0; i < parts.length; i = i + 1) {
    out.push(parts[i] + '|')
  }
  let total = 0
  for (let i = 0; i < out.length; i = i + 1) {
    total = total + out[i].charCodeAt(0) + out[i].length
  }
  return total
}

let total = 0
const n = parseInt(process.argv[2], 10)
const line = process.argv[3]
for (let i = 0; i < n; i = i + 1) {
  total = total + rebuild(line)
}
console.log(total)
