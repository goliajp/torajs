// a UTF-16 parent, and a literal past Latin-1, both take the general
// path; a Latin-1 parent with a wide literal widens the result
let total = 0
for (const p of 'あい,う,,えおか'.split(',')) {
  const s = p + '|'
  const t = p + '中'
  console.log(s, s.length, t, t.length, s.charCodeAt(0), t.charCodeAt(t.length - 1))
  total = total + s.length + t.length
}
for (const p of 'ab,c,'.split(',')) {
  const t = p + '中'
  const u = p + '😀'
  console.log(t, t.length, u, u.length, t.charCodeAt(t.length - 1))
  total = total + t.length + u.length
}
// a Latin-1 non-ASCII parent
for (const p of 'café,naïve'.split(',')) {
  const s = p + '!'
  console.log(s, s.length, s.charCodeAt(3), JSON.stringify(s))
  total = total + s.length
}
console.log(total)
