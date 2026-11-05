const v = 1
function f(c: boolean) {
  const t: typeof v = "q"
  if (c) {
    var v = "s"
  }
  return t + v
}
console.log(f(true), f(false))
function g() {
  for (let i = 0; i < 2; i++) {
    var w = i * 1.5
  }
  const u: typeof w = 7.25
  return u + w
}
console.log(g())
function k(n: number) {
  try {
    var e = "ok"
  } catch (_) {}
  const m: typeof e = e + n
  return m.length
}
console.log(k(42))
