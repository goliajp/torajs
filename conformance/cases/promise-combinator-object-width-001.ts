// `Promise.all` over promises of an object (one adopted from another
// async function, one settled with a literal): each element of the
// result, destructured and read through a typed parameter, keeps its
// fractional field (§27.2.4.1)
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
async function lit(): Promise<Foo> {
  return { n: 3, m: 2.5 };
}
(async () => {
  const [x] = await Promise.all([f()]);
  const [y] = await Promise.all([lit()]);
  console.log(show(x), show(y));
})();
