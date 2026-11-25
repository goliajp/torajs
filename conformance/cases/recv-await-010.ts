// A binding annotated `Promise<C>` whose initializer resolves a value
// of any kind holds a promise of that value, so returning it proves no
// `C`, nor does a `.then` whose handler declares no return.

class C { each(cb: (n: number) => void): void { cb(1); } }
class D { each(cb: (s: string) => void): void { cb("x"); } }
function g(): any { return new D(); }
function mk(): Promise<C> { const p: Promise<C> = Promise.resolve(g()); return p; }
function mk2(): Promise<C> { return mk().then((v) => v); }
async function main(): Promise<void> {
  const x = await mk();
  x.each((v) => console.log(typeof v, v));
  const y = await mk2();
  y.each((w) => console.log(typeof w, w));
}
main();
