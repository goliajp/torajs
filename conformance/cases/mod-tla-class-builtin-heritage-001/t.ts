// classes over a builtin constructor and a NativeError, declared in an
// awaiting module that the entry imports
console.log("t before");
export class Counts extends Map<string, number> {
  bump(k: string): number {
    const n = (this.get(k) ?? 0) + 1;
    this.set(k, n);
    return n;
  }
}
export class Bad extends TypeError {
  constructor(m: string) {
    super(m);
    this.name = "Bad";
  }
}
await 0;
const c = new Counts();
c.bump("a");
console.log("t after", c.bump("a"), c.size, c instanceof Map);
