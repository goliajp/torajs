// a split loop whose body reads its part only through the view, left
// early; each helper before it leaves a trimmed view of its own string
// in the stack the loop's frame reuses. the strings must survive.
function victim(line: string, depth: number): string {
  if (depth > 0) {
    return victim(line, depth - 1)
  }
  for (const p of line.split(',')) {
    const s = p + ';'
    if (s.length > 2) {
      throw new Error(s)
    }
  }
  return 'none'
}
function call(line: string): string {
  try {
    return victim(line, 0)
  } catch (e) {
    return 'caught ' + (e as Error).message
  }
}

function trimmed0(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed0(line, depth - 1)
  }
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    n += t === 'tail' ? 2 : 1
  }
  return n - (0)
}

function trimmed1(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed1(line, depth - 1)
  }
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t.startsWith('ta')) {
      n += 3
    }
  }
  return n - (0)
}

function trimmed2(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed2(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t.startsWith('ta')) {
      n += 3
    }
  }
  return n + a0 - (0 + a0)
}

function trimmed3(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed3(line, depth - 1)
  }
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t === 'tail' || t === 'kept') {
      n += i
    }
  }
  return n - (0)
}

function trimmed4(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed4(line, depth - 1)
  }
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t.includes('ai')) {
      n += 5
    }
  }
  return n - (0)
}

function trimmed5(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed5(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t.includes('ai')) {
      n += 5
    }
  }
  return n + a0 - (0 + a0)
}

function trimmed6(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed6(line, depth - 1)
  }
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t !== 'kept') {
      n += 9
    }
    n += 1
  }
  return n - (0)
}

function trimmed7(line: string, depth: number): number {
  if (depth > 0) {
    return trimmed7(line, depth - 1)
  }
  const a0 = depth * 1.5 + line.length
  const parts = line.split(',')
  let n = 0
  for (let i = 0; i < parts.length; i++) {
    const t = parts[i].trim()
    if (t !== 'kept') {
      n += 9
    }
    n += 1
  }
  return n + a0 - (0 + a0)
}

const argc = process.argv.length > 0 ? 1 : 2
let held0 = ' kept '.repeat(argc * 4) + ', tail '
let held1 = ' kept '.repeat(argc * 4) + ', tail '
let held2 = ' kept '.repeat(argc * 4) + ', tail '
let held3 = ' kept '.repeat(argc * 4) + ', tail '
let held4 = ' kept '.repeat(argc * 4) + ', tail '
let held5 = ' kept '.repeat(argc * 4) + ', tail '
let held6 = ' kept '.repeat(argc * 4) + ', tail '
let held7 = ' kept '.repeat(argc * 4) + ', tail '
const r0 = trimmed0(held0, 0)
let j0 = ''
try {
  j0 = victim('a,bb,ccc', 0)
} catch (e) {
  j0 = 'caught ' + (e as Error).message
}
const r1 = trimmed1(held1, 0)
let j1 = ''
try {
  j1 = victim('a,bb,ccc', 0)
} catch (e) {
  j1 = 'caught ' + (e as Error).message
}
const r2 = trimmed2(held2, 0)
let j2 = ''
try {
  j2 = victim('a,bb,ccc', 0)
} catch (e) {
  j2 = 'caught ' + (e as Error).message
}
const r3 = trimmed3(held3, 0)
let j3 = ''
try {
  j3 = victim('a,bb,ccc', 0)
} catch (e) {
  j3 = 'caught ' + (e as Error).message
}
const r4 = trimmed4(held4, 0)
let j4 = ''
try {
  j4 = victim('a,bb,ccc', 0)
} catch (e) {
  j4 = 'caught ' + (e as Error).message
}
const r5 = trimmed5(held5, 0)
let j5 = ''
try {
  j5 = victim('a,bb,ccc', 0)
} catch (e) {
  j5 = 'caught ' + (e as Error).message
}
const r6 = trimmed6(held6, 0)
let j6 = ''
try {
  j6 = victim('a,bb,ccc', 0)
} catch (e) {
  j6 = 'caught ' + (e as Error).message
}
const r7 = trimmed7(held7, 0)
let j7 = ''
try {
  j7 = victim('a,bb,ccc', 0)
} catch (e) {
  j7 = 'caught ' + (e as Error).message
}
const fresh: string[] = []
for (let i = 0; i < 64; i++) {
  fresh.push('Z'.repeat(argc * 31))
}
console.log(0, r0, j0, JSON.stringify(held0))
console.log(1, r1, j1, JSON.stringify(held1))
console.log(2, r2, j2, JSON.stringify(held2))
console.log(3, r3, j3, JSON.stringify(held3))
console.log(4, r4, j4, JSON.stringify(held4))
console.log(5, r5, j5, JSON.stringify(held5))
console.log(6, r6, j6, JSON.stringify(held6))
console.log(7, r7, j7, JSON.stringify(held7))
console.log(fresh.length)
