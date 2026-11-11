// A default whose closure reads a later parameter, with `any` arguments
// for both: the closure runs while that parameter is still in its dead
// zone, so the call throws a ReferenceError (§10.2.11), whatever the
// later argument holds.

function h(x: number = (() => y)(), y: number = 1) {
  return x
}
function h2(x: number = (function () { return y })(), y: number = 1) {
  return x
}
function h3(x: number = [() => y][0](), y: number = Math.floor(1.5)) {
  return x
}
class K {
  m(x: number = (() => y)(), y: number = 1) {
    return x
  }
}
function outer(k: number) {
  function f(x: number = (() => y + k)(), y: number = 1) {
    return x
  }
  const u: any = undefined
  const w: any = 5
  try {
    console.log(f(u, w))
  } catch (e) {
    console.log("f", e instanceof ReferenceError)
  }
  console.log(f(2, w))
}
const u: any = undefined
const w: any = 5
const s: any = "5"
try {
  console.log(h(u, w))
} catch (e) {
  console.log("h", e instanceof ReferenceError)
}
try {
  console.log(h(u, s))
} catch (e) {
  console.log("hs", e instanceof ReferenceError)
}
try {
  console.log(h2(u, w))
} catch (e) {
  console.log("h2", e instanceof ReferenceError)
}
try {
  console.log(h3(u, w))
} catch (e) {
  console.log("h3", e instanceof ReferenceError)
}
try {
  console.log(new K().m(u, w))
} catch (e) {
  console.log("K", e instanceof ReferenceError)
}
console.log(h(s, w), h2(7, u), new K().m(s))
outer(1)
