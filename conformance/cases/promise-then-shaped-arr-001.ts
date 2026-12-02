// Array-typed and container-typed handler parameters on a
// `Promise<any>` receiver, handed a value of another kind: the handler
// sees that value (§27.2.5.4), so a `number[]` parameter holding an
// object has no `length`, a `{a}[]` holding a number array has elements
// with no `a`, and a Map, Set or bigint parameter holding an array is an
// array.

async function arr() {
  await 0;
  return [1, 2, 3];
}
async function obj() {
  await 0;
  return { a: 1 };
}

const a1: Promise<any> = obj();
console.log(await a1.then((p: number[]) => p.length));
const a2: Promise<any> = arr();
console.log(
  await a2.then((p: { a: number }[]) => {
    console.log(p.length, p[0].a);
    return 7;
  }),
);
const a3: Promise<any> = arr();
console.log(await a3.then((m: Map<string, number>) => m.size));
const a4: Promise<any> = arr();
console.log(await a4.then((s: Set<number>) => s.size));
const a5: Promise<any> = arr();
console.log(await a5.then((b: bigint) => typeof b));
const a6: Promise<any> = arr();
console.log(await a6.then((p: { a: number } | null) => (p === null ? -1 : p.a)));
