// A conditional with an `any` branch, and an `any` value assigned to an
// annotated `number` / `boolean` binding later, bind the value as it
// is: a string stays a string under either annotation.

const anyv: any = "3"
const anyn: any = 5
function run(c: boolean) {
  const n: number = c ? anyv : 1
  console.log(typeof n, n + 1)
  let k: number = 2
  k = anyv
  console.log(typeof k, k + 1)
  let b: boolean = false
  b = anyv
  console.log(typeof b, b)
  let j: number = 0
  j = c ? anyn : anyv
  console.log(typeof j, j + 1)
}
run(true)
run(false)

let top: number = 1
top = anyv
console.log(typeof top, top + 1)
