// A function-typed handler parameter handed an object that is not
// callable: the handler body's call throws a TypeError (§7.3.14 Call
// step 2), on the fulfilled and on the rejected side alike, whether the
// promise settled through an untyped body, a typed one or
// `Promise.reject`. The object is never called as if it were a closure.

async function obj() {
  await 0;
  return { x: 1 };
}
async function objTyped(): Promise<{ x: number }> {
  await 0;
  return { x: 1 };
}
async function thrower() {
  await 0;
  throw { x: 1 };
}

const q1: Promise<any> = obj();
try {
  console.log(await q1.then((cb: () => number) => cb()));
} catch (e) {
  console.log("then untyped", e instanceof TypeError);
}
const q2: Promise<any> = objTyped();
try {
  console.log(await q2.then((cb: () => number) => cb()));
} catch (e) {
  console.log("then typed", e instanceof TypeError);
}
const q3: Promise<any> = thrower();
try {
  console.log(await q3.catch((cb: () => number) => cb()));
} catch (e) {
  console.log("catch thrown", e instanceof TypeError);
}
const q4: Promise<any> = Promise.reject({ x: 1 });
try {
  console.log(await q4.catch((cb: () => number) => cb()));
} catch (e) {
  console.log("catch rejected", e instanceof TypeError);
}
