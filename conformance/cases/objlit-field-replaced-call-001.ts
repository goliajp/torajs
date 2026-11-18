// Calls through a function member, a method, or a member of an object
// member of an object literal, after a holder the checker sees as `any`
// replaced it: the call reads the member first (§13.3.6.1) and calls
// what the store left there with the receiver as `this`, or throws the
// TypeError a value that is no function gives.
function attempt(label: string, read: () => unknown): void {
  try {
    console.log(label, read());
  } catch (e) {
    console.log(label, "THROW", e instanceof TypeError);
  }
}
const make = () => ({
  tag: "m",
  f: (n: number) => n + 1,
  g: { m() { return 1; } },
  twice(n: number) {
    return this.f(n) * 2;
  },
  inner() {
    return this.g.m();
  },
  label() {
    return "plain";
  },
  show() {
    return this.label() + ":" + this.tag;
  },
  optional() {
    return this.f?.(1);
  },
  viaCall() {
    return this.f.call(this, 10);
  },
});
const o = make();
attempt("untouched", () => o.twice(1) + " " + o.inner() + " " + o.show());
o.f = (n: number) => n * 10 + 1;
attempt("function replaced", () => o.twice(2));
attempt("optional call", () => o.optional());
attempt(".call", () => o.viaCall());
o.g = { m() { return 2; } };
attempt("member's method", () => o.inner());
const donor = {
  tag: "d",
  label() {
    return "donor " + this.tag;
  },
};
o.label = donor.label;
attempt("method replaced", () => o.show());
const p = make();
p.f = 5;
attempt("not a function", () => p.twice(1));
p.g = {};
attempt("member lacks the method", () => p.inner());
