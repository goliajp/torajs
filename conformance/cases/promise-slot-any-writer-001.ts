// A binding annotated `Promise<T>` and initialized with a value typed
// `any` (a call answering `any`, a read of one) holds whatever promise
// the value is: the settled value has the layout its writer gave it, so
// it is read on the any lanes, as it is for an initializer typed
// `Promise<any>`.
function objOf(n: any): any {
  return Promise.resolve({ n: n });
}
function listOf(a: any, b: any): any {
  return Promise.resolve([a, b]);
}

async function main(): Promise<void> {
  const qf: Promise<{ n: number }> = objOf(2.5);
  const o = await qf;
  console.log("call", o.n + 1, typeof o.n);
  const held: any = objOf(4);
  const qh: Promise<{ n: number }> = held;
  console.log("read", (await qh).n + 1);
  const qs: Promise<{ n: number }> = objOf("s");
  console.log("string field", (await qs).n + 1);
  const ql: Promise<number[]> = listOf(1.5, 2);
  const xs = await ql;
  console.log("elements", xs[0] + xs[1], xs.length);
  const lit: any = Promise.resolve({ n: 2 });
  const qi: Promise<{ n: number }> = lit;
  console.log("literal", (await qi).n + 1);
}
main();
