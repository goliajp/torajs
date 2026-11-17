// an async function returning another async function's promise, with
// and without an await before the return: the object either settles
// with is read through a typed parameter at its own field widths
interface Foo {
  n: number;
  m: number;
}
function show(v: Foo | undefined): string {
  return v === undefined ? "undef" : "n" + v.n + "m" + v.m;
}
async function g(): Promise<Foo> {
  return { n: 3, m: 2.5 };
}
async function f(): Promise<Foo> {
  return g();
}
async function f2(): Promise<Foo> {
  await 0;
  return g();
}
(async () => {
  console.log(show(await f()), show(await f2()));
})();
