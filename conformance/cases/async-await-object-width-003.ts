// an async function that returns another function's promise settles
// with that promise's object; read through a typed parameter, its
// fractional field keeps its width (§27.2.1.3.2: the result adopts it)
interface Foo {
  n: number;
  m: number;
}
function show(v: Foo | undefined): string {
  return v === undefined ? "undef" : "n" + v.n + "m" + v.m;
}
function mf(): Promise<Foo> {
  return Promise.resolve({ n: 3, m: 2.5 });
}
async function f(): Promise<Foo> {
  return mf();
}
(async () => {
  console.log(show(await f()));
  const b = await f();
  console.log(show(b), b.n, b.m);
})();
