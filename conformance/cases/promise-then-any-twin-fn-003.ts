// The other reaction slots a declared function can be handed to bare:
// `.catch(f)` and both legs of `.then(f, g)` over a `Promise<any>`. Each
// handler is called with the reason or value as it is (§27.2.5.4).

function f(x: number): number {
  console.log("ok", x, typeof x);
  return 7;
}
function g(x: number): number {
  console.log("err", typeof x, x instanceof Error);
  return 8;
}

async function ok(): Promise<any> {
  await 0;
  return "s";
}
async function bad(): Promise<any> {
  await 0;
  throw new Error("e");
}

console.log(await Promise.reject("s").catch(f));
console.log(await ok().then(f, g));
console.log(await bad().then(f, g));
