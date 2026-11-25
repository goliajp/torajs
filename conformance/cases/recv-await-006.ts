// A function declared `Promise<C>` that resolves a value of any kind
// settles whatever that value is, so awaiting it gives no `C`.

class C { each(cb: (n: number) => void): void { cb(1); } }
class D { each(cb: (s: string) => void): void { cb("x"); } }
function g(): any { return new D(); }
function mk(): Promise<C> { return Promise.resolve(g()); }
async function main(): Promise<void> {
  const x = await mk();
  x.each((v) => console.log(typeof v, v));
}
main();
