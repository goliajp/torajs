// A declared function handed bare to `.then` over a `Promise<any>`,
// whose parameter is a string, a boolean or a nullable string, settled
// with a value of another type. The body sees the value as it is
// (§10.2.1.3 binds it unconverted). Before, a number read as a string
// cell crashed, and a string read as a boolean printed `true`.

async function n42() {
  await 0;
  return 42;
}
async function hello() {
  await 0;
  return "hello";
}
async function nil() {
  await 0;
  return null;
}

function s(x: string): number {
  console.log(x, typeof x, x.length);
  return 1;
}
function b(x: boolean): number {
  console.log(x, typeof x, x ? "T" : "F");
  return 2;
}
function sn(x: string | null): number {
  console.log(x, typeof x);
  return x === null ? -1 : 4;
}

const q1: Promise<any> = n42();
const q2: Promise<any> = hello();
const q3: Promise<any> = n42();
const q4: Promise<any> = hello();
const q5: Promise<any> = nil();
console.log(await q1.then(s));
console.log(await q2.then(b));
console.log(await q3.then(sn));
// values that fit
console.log(await q4.then(s));
console.log(await q5.then(sn));
