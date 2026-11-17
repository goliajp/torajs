// an async method and an async arrow returning a promise of an object:
// the settled object is read through a typed parameter at its own
// field widths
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
class C {
  async get(): Promise<Foo> {
    return mf();
  }
}
const a1 = async (): Promise<Foo> => mf();
(async () => {
  const o = new C();
  console.log(show(await o.get()), show(await a1()));
})();
