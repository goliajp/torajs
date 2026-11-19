// Field initializers run once super() has returned: they see the
// builtin state and `this` in an arrow, and an
// initializer that throws leaves the earlier fields defined.
let log: string[] = [];
class M extends Map<string, number> {
  n = this.size;
  f = () => this.size;
  g = this.get.bind(this);
  constructor() {
    log.push("pre");
    super([["a", 1]]);
    log.push("post " + this.n + " " + this.size);
  }
}
const m = new M();
console.log(log.join(" / "), m.n);
console.log(m.f(), m.g("a") + 1);

let made: any = null;
class T extends Set<number> {
  x = "x";
  y = (made = this, true);
  z = (() => {
    throw new Error("z");
  })();
}
try {
  new T();
} catch (e) {
  console.log((e as Error).message, made instanceof T, Object.keys(made).join(","));
}
