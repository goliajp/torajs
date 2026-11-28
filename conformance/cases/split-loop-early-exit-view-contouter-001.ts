// a split loop whose body reads its part only through the view, left
// early; each helper before it leaves a trimmed view of its own string
// in the stack the loop's frame reuses. the strings must survive.
function victim(line: string, depth: number): string {
  if (depth > 0) {
    return victim(line, depth - 1)
  }
  let hits = 0
  outer: for (let k = 0; k < 1; k++) {
    for (const p of line.split(',')) {
      const s = p + ';'
      if (s.length > 2) {
        hits++
        continue outer
      }
    }
  }
  return 'hits=' + hits
}

function trimmed0(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed0(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const a1 = depth * 2.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t === 'tail') {
      n += 100
    }
    n += t.length
  }
  return n + a0 + a1 - (0 + a0 + a1)
}

function trimmed1(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed1(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const a1 = depth * 2.5 + line.length
  const a2 = depth * 3.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t === 'tail') {
      n += 100
    }
    n += t.length
  }
  return n + a0 + a1 + a2 - (0 + a0 + a1 + a2)
}

function trimmed2(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed2(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const a1 = depth * 2.5 + line.length
  const a2 = depth * 3.5 + line.length
  const a3 = depth * 4.5 + line.length
  const a4 = depth * 5.5 + line.length
  const a5 = depth * 6.5 + line.length
  const a6 = depth * 7.5 + line.length
  const a7 = depth * 8.5 + line.length
  const a8 = depth * 9.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    n += t === 'tail' ? 2 : 1
  }
  return n + a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 - (0 + a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8)
}

function trimmed3(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed3(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const a1 = depth * 2.5 + line.length
  const a2 = depth * 3.5 + line.length
  const a3 = depth * 4.5 + line.length
  const a4 = depth * 5.5 + line.length
  const a5 = depth * 6.5 + line.length
  const a6 = depth * 7.5 + line.length
  const a7 = depth * 8.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t === 'tail' || t === 'kept') {
      n += i
    }
  }
  return n + a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 - (0 + a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7)
}

function trimmed4(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed4(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const a1 = depth * 2.5 + line.length
  const a2 = depth * 3.5 + line.length
  const a3 = depth * 4.5 + line.length
  const a4 = depth * 5.5 + line.length
  const a5 = depth * 6.5 + line.length
  const a6 = depth * 7.5 + line.length
  const a7 = depth * 8.5 + line.length
  const a8 = depth * 9.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t !== 'kept') {
      n += 9
    }
    n += 1
  }
  return n + a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 - (0 + a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8)
}

const argc = process.argv.length > 0 ? 1 : 2
let held0 = ' kept '.repeat(argc * 4) + ', tail '
let held1 = ' kept '.repeat(argc * 4) + ', tail '
let held2 = ' kept '.repeat(argc * 4) + ', tail '
let held3 = ' kept '.repeat(argc * 4) + ', tail '
let held4 = ' kept '.repeat(argc * 4) + ', tail '
const r0 = trimmed0(held0, 0)
const j0 = victim('a,bb,ccc', 0)
const r1 = trimmed1(held1, 0)
const j1 = victim('a,bb,ccc', 0)
const r2 = trimmed2(held2, 0)
const j2 = victim('a,bb,ccc', 0)
const r3 = trimmed3(held3, 0)
const j3 = victim('a,bb,ccc', 0)
const r4 = trimmed4(held4, 0)
const j4 = victim('a,bb,ccc', 0)
const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
console.log(0, r0, j0, JSON.stringify(held0))
console.log(1, r1, j1, JSON.stringify(held1))
console.log(2, r2, j2, JSON.stringify(held2))
console.log(3, r3, j3, JSON.stringify(held3))
console.log(4, r4, j4, JSON.stringify(held4))
console.log(fresh.length)
