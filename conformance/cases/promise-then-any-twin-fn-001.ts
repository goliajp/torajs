// A declared function handed bare to `.then` over a `Promise<any>`.
// §27.2.5.4 calls the handler with the settled value as it is, so a
// `(x: number)` function handed a BigInt, a Map, a Set or a string sees
// that value in its parameter, and `typeof` answers its real type.
// Before, the reaction read the value into the number lane: a NaN, or a
// pointer's bits printed as a number.

async function big() {
  await 0;
  return 10n;
}
async function map() {
  await 0;
  return new Map([[1, 2]]);
}
async function set() {
  await 0;
  return new Set([3]);
}
async function str() {
  await 0;
  return "str";
}
async function num() {
  await 0;
  return 41;
}

function f(x: number): number {
  console.log(x, typeof x);
  return 7;
}

// an integer-only body
function g(x: number): number {
  const y = x | 0;
  return y + 1;
}

const q1: Promise<any> = big();
const q2: Promise<any> = map();
const q3: Promise<any> = set();
const q4: Promise<any> = str();
const q5: Promise<any> = num();
const q6: Promise<any> = str();
const q7: Promise<any> = num();
console.log(await q1.then(f));
console.log(await q2.then(f));
console.log(await q3.then(f));
console.log(await q4.then(f));
// a value that fits still takes the typed lane
console.log(await q5.then(f));
console.log(await q6.then(g));
console.log(await q7.then(g));
