// console.log leaves out an object's own non-enumerable properties at
// every nesting level and still prints those it inherits; an array's
// elements always print. An enumerable own @@toStringTag prints as a row
// when no own field does.
{
  const k: any = {};
  Object.defineProperty(k, "hid", { value: 1 });
  class K { m() {} }
  console.log(new Map<any, any>([["a", k], [k, new K()], ["n", new Map([[1, 2]])]]));
  console.log(new Set<any>([k, new K(), 1, "s"]));
  console.log([k]);
  console.log({ k });
}
{
  const s = Symbol("s"), w = Symbol("w");
  const q: any = {};
  Object.defineProperty(q, s, { value: 2, enumerable: false });
  console.log(q);
  Object.defineProperty(q, w, { get() { return 1; }, enumerable: true });
  console.log(q);
  Object.defineProperty(q, Symbol("hg"), { get() { return 1; }, enumerable: false });
  console.log(q);
}
{
  const a: any = [1, 2];
  Object.defineProperty(a, "hid", { value: 9, enumerable: false });
  console.log(a);
  a.vis = 1;
  console.log(a);
  a[Symbol("s")] = 2;
  Object.defineProperty(a, Symbol("h"), { value: 9, enumerable: false });
  console.log(a);
  const c: any = [1, 2, 3];
  Object.defineProperty(c, 1, { value: 8, enumerable: false });
  console.log(c);
}
{
  class A { m() {} get g() { return 1; } }
  class Sub extends A { n() {} }
  console.log(A.prototype);
  console.log(Sub.prototype);
  console.log(new Sub() as any);
  (A.prototype as any).added = 1;
  console.log(A.prototype);
  console.log(new A() as any);
}
{
  class D { x = 1; y = 2; }
  const d: any = new D();
  Object.defineProperty(d, "x", { enumerable: false });
  console.log(d);
  console.log(Object.keys(d));
  console.log(Object.create(d));
  class T { x = 1; }
  const t: any = new T();
  Object.defineProperty(t, "x", { enumerable: false });
  t[Symbol.toStringTag] = "Tag";
  console.log(t);
  const w: any = new D();
  w[Symbol.toStringTag] = "Tag";
  console.log(w);
  class Mo { m() {} }
  const mo: any = new Mo();
  mo[Symbol.toStringTag] = "Tag";
  console.log(mo);
  const g: any = new T();
  delete g.x;
  g[Symbol.toStringTag] = "Tag";
  console.log(g);
}
{
  const u: any = { [Symbol.toStringTag]: "T" };
  Object.defineProperty(u, "h", { value: 1, enumerable: false });
  console.log(u);
  const b: any = Object.create({ a: 1 });
  Object.defineProperty(b, "a", { value: 2, enumerable: false });
  console.log(b);
}
{
  console.log(JSON);
  console.log(Math);
  console.log(Reflect);
  console.log(Error.prototype);
}
