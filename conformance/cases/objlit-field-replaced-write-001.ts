// Writes through an object member of an object literal that a holder
// the checker sees as `any` replaced land on the new value (§10.1.9),
// and arrays and nested members read back what was stored.
function attempt(label: string, read: () => unknown): void {
  try {
    console.log(label, read());
  } catch (e) {
    console.log(label, "THROW", e instanceof TypeError);
  }
}
const make = () => ({
  f: { x: 1 },
  items: [1, 2],
  setKey(k: string, v: number) {
    this.f[k] = v;
    return JSON.stringify(this.f);
  },
  setName(v: number) {
    this.f.x = v;
    return this.f.x;
  },
  len() {
    return this.items.length;
  },
  first() {
    return this.items[0];
  },
});
const w = make();
const fresh = { x: 0 };
w.f = fresh;
attempt("write by key", () => w.setKey("q", 3));
attempt("write by name", () => w.setName(8));
attempt("the stored value took both", () => JSON.stringify(fresh));
const a = make();
a.items = [7, 8, 9];
attempt("array length", () => a.len());
attempt("array first", () => a.first());
a.items = ["s"];
attempt("array of strings", () => a.first());
const nested = make();
nested.f = { x: 1 };
const inner: any = nested.f;
inner.x = { deep: true };
attempt("nested", () => JSON.stringify(nested.f));
