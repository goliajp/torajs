type F = (x: number) => number
function k(o?: F): number { return o ? o(5) : -1 }
function make(n: number): F | undefined { return n > 0 ? (x) => x * n : undefined }
function main(s: number) {
  let acc = s
  const add: F = (x) => x + acc
  let v: F | undefined = add
  console.log(k(v), k(make(3)), k(make(0)), k())
  acc = 10
  console.log(k(v))
  const r = make(4)
  console.log(k(r))
}
main(1)
const top = make(2)
console.log(k(top))
let z: F | undefined = make(6)
console.log(k(z))
