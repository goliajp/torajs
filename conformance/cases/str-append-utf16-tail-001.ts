// `acc = acc + <UTF-16 literal>` opened inline, with the call for the
// cases the inline arm turns away placed after the function's code: a
// shared cell, a static or sliced UTF-16 left side, a Latin-1 cell, a
// cell filled to each capacity boundary, values live across the call,
// and several sites in one function sharing one literal.

function show(label: string, s: string): void {
  let sum = 0
  for (let i = 0; i < s.length; i = i + 1) {
    sum = (sum * 31 + s.charCodeAt(i)) % 1000003
  }
  console.log(label, s.length, sum, s.slice(0, 8), s.slice(s.length - 6))
}

// a shared UTF-16 cell: the other holder keeps its text
let shared = ''
for (let i = 0; i < 50; i = i + 1) {
  shared = shared + '中文'
}
const keep = shared
shared = shared + '测试'
show('keep', keep)
show('shared', shared)
for (let i = 0; i < 20; i = i + 1) {
  shared = shared + '测试'
}
show('shared2', shared)
show('keep2', keep)

// a static UTF-16 literal on the left: the first append copies it
const lit = '静态'
let fromLit = lit
for (let i = 0; i < 40; i = i + 1) {
  fromLit = fromLit + '字'
}
show('fromLit', fromLit)
console.log('lit', lit)

// a slice of a UTF-16 string on the left
const source = '前缀中文测试后缀中文测试'
let sliced = source.slice(2, 6)
for (let i = 0; i < 30; i = i + 1) {
  sliced = sliced + '片段'
}
show('sliced', sliced)
console.log('source', source)

// a Latin-1 cell meeting UTF-16 literals, then widened further
let latin = 'abc'
for (let i = 0; i < 25; i = i + 1) {
  latin = latin + 'de'
}
for (let i = 0; i < 25; i = i + 1) {
  latin = latin + '中文测试'
}
show('latin', latin)

// fill to each capacity boundary in units of one to four, then past it
for (let units = 1; units <= 4; units = units + 1) {
  for (let target = 28; target <= 36; target = target + 1) {
    let edge = ''
    for (let i = 0; i < target; i = i + 1) {
      if (units === 1) {
        edge = edge + '中'
      } else if (units === 2) {
        edge = edge + '中文'
      } else if (units === 3) {
        edge = edge + '中文测'
      } else {
        edge = edge + '中文测试'
      }
    }
    const at = edge
    edge = edge + '末'
    console.log('edge', units, target, at.length, edge.length, edge.slice(edge.length - 3))
  }
}

// values live across every append: the slow arm saves and reloads them
function carry(n: number): string {
  let acc = ''
  let a = 1
  let b = 2.5
  let c = 'x'
  for (let i = 0; i < n; i = i + 1) {
    acc = acc + '中文'
    a = a * 3 + i
    b = b + a / 7
    if (i % 17 === 0) {
      c = c + i
    }
    acc = acc + '测试'
  }
  return acc.length + ':' + a + ':' + b + ':' + c + ':' + acc.slice(acc.length - 4)
}
console.log('carry', carry(0), carry(1), carry(60))

// two accumulators, one literal at four sites
function twin(n: number): string {
  let x = ''
  let y = '甲'
  for (let i = 0; i < n; i = i + 1) {
    x = x + '中文测试'
    y = y + '中文测试'
    if (i % 5 === 0) {
      x = x + '中文测试'
      y = y + '乙'
    }
  }
  return x.length + '/' + y.length + '/' + x.slice(0, 6) + '/' + y.slice(y.length - 6)
}
console.log('twin', twin(3), twin(45))

// an append inside a callback, the accumulator a closure's
let viaClosure = ''
const add = (k: number): void => {
  for (let i = 0; i < k; i = i + 1) {
    viaClosure = viaClosure + '回'
  }
}
add(10)
const snap = viaClosure
add(10)
show('closure', viaClosure)
show('snap', snap)
