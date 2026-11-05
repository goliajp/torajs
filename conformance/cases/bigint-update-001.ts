// `++` / `--` on a bigint binding step it as a BigInt (§13.4.4.1:
// ToNumeric hands the BigInt back, then BigInt::add(x, 1n)).
let k: bigint = 1n;
console.log(k++, typeof k, k);
console.log(k--, k);
console.log(++k, k);
console.log(--k, k);
k += 1n;
console.log(k);

let j = 10n;
j++;
console.log(j);

function f(n: bigint): bigint {
  let m = n;
  m++;
  ++m;
  --m;
  return m;
}
console.log(f(5n));

const big = 2n ** 70n;
let b = big;
b++;
console.log(b, big);

let total = 0n;
for (let i = 0n; i < 5n; i++) {
  total += i;
}
console.log(total);

function bump(): bigint {
  return k++;
}
console.log(bump(), bump(), k);

let c = -1n;
const tick = (): bigint => ++c;
console.log(tick(), tick(), c);

let held = 7n;
const before = held--;
console.log(before, held, typeof before);
