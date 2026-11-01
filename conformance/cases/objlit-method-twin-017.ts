// an object rest pattern copies a literal's methods onto a fresh object
// without the fields it names, and the copy calls them with itself as
// receiver
function mk(seed: number) {
  return {
    _a: 100,
    _b: 200,
    _v: seed,
    get(): number {
      return this._v + this._b;
    },
    set(n: number) {
      this._v = n;
    },
  };
}
function run() {
  const { _a, _b, ...rest } = mk(1);
  rest.set(5);
  console.log(_a, rest.get(), rest._v);
  const o = mk(2);
  const { _a: x, ...r2 } = o;
  console.log(x, r2.get());
}
run();
const { _a, ...top } = mk(3);
console.log(_a, top.get(), mk(6).get());
