// `Promise.race` over a promise of an object: the winner, read through
// a typed parameter, keeps its fractional field (§27.2.4.5)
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
(async () => {
  const r = await Promise.race([f()]);
  console.log(show(r));
})();
