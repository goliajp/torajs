// A function declared to return `C` that returns a value of any kind
// returns that value, so resolving its result proves no `C`; a `.then`
// whose handler declares `C` does.

class C { each(cb: (n: number) => void): void { cb(1); } }
class D { each(cb: (s: string) => void): void { cb("x"); } }
function g(): any { return new D(); }
function h(): C { return g(); }
function mk(): Promise<C> { return Promise.resolve(h()); }
function mk2(): Promise<C> { return Promise.resolve(2).then((n): C => new C()); }
async function main(): Promise<void> {
  const x = await mk();
  x.each((v) => console.log(typeof v, v));
  const y = await mk2();
  y.each((w) => console.log(typeof w, w));
}
main();
