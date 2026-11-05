// ToInt32 of a number read at run time, through `| 0`, `>>> 0`, `~`
// and `<< 1`: values that truncate in range, wrap modulo 2^32, sit on
// either side of and exactly at 2^62 (where a 64-bit truncation stops
// being enough), at -2^63 and past it, with a shift of 31 and of 32
// from the fraction field, and the NaN and infinities that answer 0.
const src =
  process.argv[2] ??
  '0,-0,-1.5,2147483647.5,2147483648,-2147483649,4294967301,-9007199254740991,' +
    '4611686018427386880,4611686018427387904,-4611686018427387904,4611686018427390976,' +
    '-9223372036854775808,-9223372036854786048,1e20,' +
    '1.5e25,3e25,NaN,Infinity,-Infinity'
const xs: number[] = src.split(',').map((s) => Number(s))

for (let i = 0; i < xs.length; i++) {
  const x = xs[i]
  console.log(String(x), x | 0, x >>> 0, ~x, x << 1)
}

// a sum of conversions, so the result also feeds arithmetic
let acc = 0
for (let i = 0; i < xs.length; i++) acc = (acc + (xs[i] | 0)) | 0
console.log(acc)
