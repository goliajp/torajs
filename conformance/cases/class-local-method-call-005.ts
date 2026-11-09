// a getter answers a class instance whose method is called next
class Inner {
  name(): string {
    return "inner";
  }
}
class Outer {
  private i = new Inner();
  get inner(): Inner {
    return this.i;
  }
  describe(prefix: string): string {
    const o = new Outer();
    return prefix + o.inner.name();
  }
  static make(tag: string): string {
    const o = new Outer();
    return tag + o.inner.name();
  }
}
console.log(new Outer().describe("> "));
console.log(Outer.make("# "));
