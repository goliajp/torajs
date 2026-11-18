// An object member of an object literal, replaced through a holder the
// checker sees as `any`, reads back the new value through `this`
// (§10.1.9 OrdinarySet stores it, §10.1.8.1 [[Get]] answers it), by
// key, by name and whole, whatever the new value's shape.
function attempt(label: string, read: () => unknown): void {
  try {
    console.log(label, read());
  } catch (e) {
    console.log(label, "THROW", e instanceof TypeError);
  }
}
const make = () => ({
  f: { x: 1 },
  byKey(k: string) {
    return this.f[k];
  },
  byName() {
    return this.f.x;
  },
  whole() {
    return this.f;
  },
});
const same = make();
same.f = { x: 2 };
attempt("same key", () => same.byKey("x"));
attempt("same name", () => same.byName());
const other = make();
other.f = { a: 1, x: 7 };
attempt("other key", () => other.byKey("a"));
attempt("other name", () => other.byName());
attempt("other whole", () => JSON.stringify(other.whole()));
const empty = make();
empty.f = {};
attempt("empty key", () => empty.byKey("x"));
attempt("empty name", () => empty.byName());
const parsed = make();
parsed.f = JSON.parse('{"x":3,"y":[1,2]}');
attempt("parsed key", () => JSON.stringify(parsed.byKey("y")));
attempt("parsed name", () => parsed.byName());
const untouched = make();
attempt("untouched name", () => untouched.byName());
attempt("untouched whole", () => JSON.stringify(untouched.whole()));
const replaced = make();
const orig = replaced.f;
replaced.f = { x: 5 };
attempt("replaced", () => replaced.byName());
replaced.f = orig;
attempt("written back", () => replaced.byName() + " " + (replaced.whole() === orig));
