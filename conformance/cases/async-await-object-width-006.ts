// a promise of an object handed to a typed promise parameter and
// awaited there: the settled object keeps its field widths
interface Foo {
  n: number;
  m: number;
}
function show(v: Foo | undefined): string {
  return v === undefined ? "undef" : "n" + v.n + "m" + v.m;
}
async function mf(): Promise<Foo> {
  return { n: 3, m: 2.5 };
}
async function f(): Promise<Foo> {
  return mf();
}
async function use(p: Promise<Foo>) {
  console.log(show(await p));
}
use(f());
