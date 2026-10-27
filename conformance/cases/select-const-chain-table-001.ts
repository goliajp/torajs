// An if / else-if chain on one value that only picks constants, run
// over every code unit of a probe string: the punctuator shape, other
// key sets, sparse keys, negative keys and values, a repeated key, a
// ternary chain, values too wide to pack, and a chain whose arm has a
// side effect. Each loop folds its picks into a running hash.

let src = ''
for (let c = 0; c < 140; c++) src = src + String.fromCharCode(c)
src = src + String.fromCharCode(1000, 50000, 65535)

function punct(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    let kind = 6
    if (c === 43) kind = 2
    else if (c === 45) kind = 3
    else if (c === 42) kind = 4
    else if (c === 40) kind = 5
    h = (h * 31 + kind) % 1000003
  }
  return h
}

function odd(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    let r = 0
    if (c === 1) r = 10
    else if (c === 3) r = 11
    else if (c === 5) r = 12
    else if (c === 7) r = 13
    h = (h * 31 + r) % 1000003
  }
  return h
}

function sparse(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    let r = 9
    if (c === 7) r = 1
    else if (c === 1000) r = 2
    else if (c === 50000) r = 3
    else if (c === 10) r = 4
    h = (h * 31 + r) % 1000003
  }
  return h
}

function negative(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i) - 50
    let r = -1
    if (c === -8) r = -100
    else if (c === -6) r = 50
    else if (c === -5) r = 7
    else if (c === -3) r = 0
    h = (h * 31 + r + 200) % 1000003
  }
  return h
}

function repeated(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    let r = 9
    if (c === 72) r = 1
    else if (c === 74) r = 2
    else if (c === 72) r = 3
    else if (c === 76) r = 4
    h = (h * 31 + r) % 1000003
  }
  return h
}

function ternary(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    const r = c === 100 ? 7 : c === 101 ? 3 : c === 103 ? 1 : c === 104 ? 0 : 5
    h = (h * 31 + r) % 1000003
  }
  return h
}

function wide(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    let r = 0
    if (c === 20) r = 255
    else if (c === 21) r = 200
    else if (c === 22) r = 150
    else if (c === 28) r = 100
    h = (h * 31 + r) % 1000003
  }
  return h
}

let calls = 0
function effect(s: string): number {
  let h = 0
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    let r = 0
    if (c === 81) r = 4
    else if (c === 82) {
      calls = calls + 1
      r = 5
    } else if (c === 83) r = 6
    else if (c === 84) r = 7
    h = (h * 31 + r) % 1000003
  }
  return h
}

console.log(punct(src), odd(src), sparse(src), negative(src))
console.log(repeated(src), ternary(src), wide(src), effect(src), calls)
