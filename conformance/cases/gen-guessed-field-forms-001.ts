// The local in a class generator method, a generator expression and an
// object literal generator method.
const n0 = process.argv.length > 100 ? 9 : 2;
class C {
  k = 1;
  *g(n: number) {
    const m = [n].map((x) => x + 1);
    yield m[0] + this.k;
  }
}
for (const v of new C().g(n0)) console.log(v, typeof v);
const e = function* (n: number) {
  const m = [n].map((x) => x + 1);
  yield m[0];
};
for (const v of e(n0)) console.log(v, typeof v);
const o = {
  *g(n: number) {
    const m = [n].map((x) => x + 1);
    yield m[0];
  },
};
for (const v of o.g(n0)) console.log(v, typeof v);
