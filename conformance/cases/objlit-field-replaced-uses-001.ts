// What a method makes of an object member of an object literal after a
// holder the checker sees as `any` replaced it: every use reads the
// value the store left (§10.1.8.1), not the cell the literal built.
function attempt(label: string, read: () => unknown): void {
  try {
    console.log(label, read());
  } catch (e) {
    console.log(label, "THROW", e instanceof TypeError);
  }
}
const shared = { x: 4, y: 6 };
const make = () => ({
  f: { x: 1 },
  is(v: unknown) {
    return this.f === v;
  },
  kind() {
    return typeof this.f;
  },
  truthy() {
    return this.f ? "yes" : "no";
  },
  has(k: string) {
    return k in this.f;
  },
  keys() {
    return Object.keys(this.f).join(",");
  },
  forIn() {
    const ks: string[] = [];
    for (const k in this.f) ks.push(k);
    return ks.join(",");
  },
  spread() {
    return JSON.stringify({ ...this.f, z: 0 });
  },
  destruct() {
    const { f } = this;
    return JSON.stringify(f);
  },
  pass() {
    return JSON.stringify(this.f);
  },
  opt() {
    return this.f?.x;
  },
  values() {
    return JSON.stringify(Object.values(this));
  },
});
const o = make();
o.f = shared;
attempt("===", () => o.is(shared));
attempt("typeof", () => o.kind());
attempt("truthy", () => o.truthy());
attempt("in", () => o.has("y"));
attempt("keys", () => o.keys());
attempt("for-in", () => o.forIn());
attempt("spread", () => o.spread());
attempt("destructure", () => o.destruct());
attempt("argument", () => o.pass());
attempt("optional", () => o.opt());
attempt("values", () => o.values());
attempt("whole object", () => JSON.stringify(o));
