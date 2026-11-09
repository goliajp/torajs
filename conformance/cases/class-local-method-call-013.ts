// a method value called on a foreign receiver: a field destructured from
// `this` is whatever that receiver holds
class Inner {
  name(): string {
    return "inner";
  }
}
class Outer {
  inner = new Inner();
  describe(prefix: string): string {
    const { inner } = this;
    return prefix + inner.name();
  }
}
const d: any = new Outer().describe;
console.log(d.call({ inner: { name: () => "foreign" } }, "> "));
console.log(new Outer().describe("# "));
