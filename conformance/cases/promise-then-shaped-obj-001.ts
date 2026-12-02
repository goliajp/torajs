// A typed `.then` handler on a `Promise<any>` receives the settled value
// as it is (§27.2.5.4; §10.2.1.3 binds it unconverted): an object-shaped
// parameter handed an array reads `undefined` for the field the array
// lacks, and one handed an object that has the field reads it. Whether
// the promise settled through an untyped body or a typed one, and
// whether the handler is a declared function, an alias of one or an
// arrow, the parameter's type is only an annotation here.

async function arr() {
  await 0;
  return [1, 2, 3];
}
async function arrTyped(): Promise<number[]> {
  await 0;
  return [1, 2, 3];
}
async function fit() {
  await 0;
  return { a: 5 };
}
async function ext() {
  await 0;
  return { a: 5, b: "x" };
}
function f(p: { a: number }): number {
  console.log(typeof p, p.a);
  return 7;
}

const p1: Promise<any> = arr();
console.log(await p1.then(f));
const h = f;
const p2: Promise<any> = arr();
console.log(await p2.then(h));
const p3: Promise<any> = arr();
console.log(await p3.then((p: { a: number }) => p.a));
const p4: Promise<any> = arrTyped();
console.log(await p4.then(f));
const p5: Promise<any> = fit();
console.log(await p5.then(f));
const p6: Promise<any> = ext();
console.log(await p6.then((p: { a: number }) => p.a));
const p7 = arr();
const p8: Promise<any> = p7;
console.log(await p8.then(f));
