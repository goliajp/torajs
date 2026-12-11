// §10.1.14 GetPrototypeFromConstructor: a function whose `prototype` is
// not an object constructs instances that inherit from %Object.prototype%
function mk(): any {
  return function (this: any) {
    this.a = 1;
  };
}
for (const v of [null, true, 1, "s", 1n, Symbol("q")] as any[]) {
  const G: any = mk();
  G.prototype = v;
  const o = new G();
  const r = Reflect.construct(G, []);
  console.log(typeof v, o.a, Object.getPrototypeOf(o) === Object.prototype, r.a, Object.getPrototypeOf(r) === Object.prototype);
  console.log(o instanceof Object, Object.prototype.hasOwnProperty.call(o, "a"), String(G.prototype));
}
const H: any = mk();
const p = { tag: "p" };
H.prototype = p;
console.log(Object.getPrototypeOf(new H()) === p, new H().tag, new H() instanceof H);
const K: any = mk();
console.log(Object.getPrototypeOf(new K()) === K.prototype, new K().constructor === K);
