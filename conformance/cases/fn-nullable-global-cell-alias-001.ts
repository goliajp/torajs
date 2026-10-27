// A nullable function binding initialized from a module-level binding
// whose slot holds a closure, read at top level and inside a function.
type F = (x: number) => number
type G = (x: number) => unknown
type H = (x: number) => number
const f: H = (x) => x + 1
const fu: F | undefined = (x) => x + 1
let g: H | undefined = undefined
function set() {
  g = f
}
set()
function use() {
  const h: H | undefined = g
  return h!(2)
}
console.log(use())
const h: H | undefined = g
console.log(h!(3))
let d: H | undefined = (x) => x * 2
function setD() {
  d = f
}
setD()
const e: H | undefined = d
console.log(e!(4))
let w: G | undefined = undefined
function setW() {
  w = fu
}
setW()
console.log(w!(5))
const v: G | undefined = w
console.log(v!(6))
