// `super` in an object literal's async and generator methods, in the
// body and in a parameter default, reads off the literal's prototype
const sup = {
  method() { return "sup"; },
  v: 3,
};
const child = {
  async method() {
    const x = await super.method();
    return x + ":" + super.v + ":" + super["method"]();
  },
  async withDefault(x = super.method(), y = super.v) {
    return (await x) + y;
  },
  *gen() {
    yield super.method();
    yield super.v;
    yield super["method"]();
  },
  *genDefault(a = super.v) {
    yield a;
  },
};
Object.setPrototypeOf(child, sup);
child.method().then((v) => console.log("async", v));
child.withDefault().then((v) => console.log("default", v));
for (const v of child.gen()) console.log("gen", v);
console.log("genDefault", child.genDefault().next().value);
