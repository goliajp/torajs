// A rejection carries no static type (§27.2.5.4 hands the reason to the
// handler as it is), so an object-shaped `.catch` handler, or a `.then`
// second argument, handed an array reads `undefined` for its field.
// The same holds for the fulfilled side of a two-handler `.then` on a
// `Promise<any>`.

async function thrower() {
  await 0;
  throw [1, 2, 3];
}
async function arr() {
  await 0;
  return [1, 2, 3];
}
function f(p: { a: number }): number {
  console.log(typeof p, p.a);
  return 7;
}

const c1: Promise<any> = thrower();
console.log(await c1.catch((p: { a: number }) => p.a));
const c2: Promise<any> = thrower();
console.log(await c2.catch(f));
const c3: Promise<any> = Promise.reject([1, 2, 3]);
console.log(await c3.catch(f));
const c4: Promise<any> = thrower();
console.log(await c4.then((v: number) => v + 1, f));
const c5: Promise<any> = arr();
console.log(await c5.then(f, (e: number) => e));
