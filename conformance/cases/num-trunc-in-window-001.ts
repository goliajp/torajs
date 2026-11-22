// Products bounded inside 2^53 whose only reason to be computed in
// doubles is the -0 a zero times a negative mints. Under a truncation
// -0 and +0 are the same integer, so these answer the exact product's
// low bits; the -0 stays visible where nothing truncates.
let vv = 0
let negK = 0
let negProd = 0
let cast = 0
let imul = 0
let rem = 0
let zeros = 0
for (let i = 0; i < 600; i = i + 1) {
  for (let j = 0; j < 400; j = j + 1) {
    const x = i - 300
    const y = j - 200
    vv = (vv ^ ((x * y) | 0)) | 0
    negK = (negK ^ ((x * -40503) | 0)) | 0
    negProd = (negProd ^ (-(x * y) | 0)) | 0
    cast = (cast ^ ((x * y as number) & 0xffffff)) | 0
    imul = (imul ^ Math.imul(x * y, 3)) | 0
    rem = (rem ^ (((x * y) % 1000) | 0)) | 0
    if (Object.is(x * y, -0)) zeros = zeros + 1
  }
}
console.log(vv, negK, negProd, cast, imul, rem, zeros)

let z = 0
let m = -5
for (let i = 0; i < 3; i = i + 1) {
  z = z * 2
  m = m - 1
}
console.log((z * m) | 0, Object.is((z * m) | 0, -0), Object.is(z * m, -0), ~(z * m))
