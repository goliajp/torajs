// ++ / -- on an any binding whose valueOf stores into that same binding:
// the old value is coerced once, the binding takes old +/- 1 afterwards,
// and the object valueOf runs on stays alive through the call
function local() {
  let x: any = { v: 1, valueOf() { x = 5; return this.v } }
  const a = x++
  console.log("local post", a, x)
  x = { v: 2, valueOf() { x = 6; return this.v } }
  const b = ++x
  console.log("local pre", b, x)
  x = { v: 3, s: "abc".repeat(2), valueOf() { x = "q"; return this.v + this.s.length } }
  const c = x--
  console.log("local dec", c, x)
  x = { v: 4, valueOf() { x = { w: 1 }; return this.v } }
  console.log("local obj", x++, x)
  x = { valueOf() { x = 9; return 10n } }
  console.log("local bigint", x++, x)
}
local()

let m: any = { v: 11, valueOf() { m = 5; return this.v } }
console.log("module post", m++, m)
m = { v: 12, valueOf() { m = [1, 2]; return this.v } }
console.log("module pre", ++m, m)
m = { v: 13, valueOf() { m = 0; return this.v } }
console.log("module dec", m--, m)

var g: any = { v: 21, valueOf() { g = 5; return this.v } }
console.log("var post", g++, g)
g = { v: 22, valueOf() { g = "z"; return this.v } }
console.log("var pre", --g, g)

function outer() {
  let c: any = 0
  const set = (v: any) => { c = v }
  const bump = () => c++
  const pre = () => ++c
  c = { v: 31, valueOf() { set(5); return this.v } }
  console.log("captured post", bump(), c)
  c = { v: 32, valueOf() { set({ k: 1 }); return this.v } }
  console.log("captured pre", pre(), c)
  c = 1n
  bump()
  console.log("captured bigint", c, typeof c)
}
outer()

class K {
  static s: any = 0
}
K.s = { v: 41, valueOf() { K.s = 5; return this.v } }
console.log("static post", K.s++, K.s)

let n: any = 1n
n++
console.log("bigint", n, typeof n)
console.log("bigint pre", ++n, --n, n--, n)

// numbers step without ToPrimitive; an int32 leaving its range widens
let big: any = 2147483647
big++
let low: any = -2147483648
low--
let z: any = -0
const zo = z++
let h: any = 0.1
--h
let nan: any = NaN
nan++
console.log("numbers", big, big + 1, low, Object.is(zo, -0), z, h, nan, ++big)
