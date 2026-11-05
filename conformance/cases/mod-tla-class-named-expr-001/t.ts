// a class expression named K binds its own K around its bodies
// (§15.7.14 step 3), so a read of K in them is that class, not the
// module's class K, which is still in its dead zone (§8.1.1.1 step 4)
const seen: string[] = [];
const g = class K {
  static n(): string {
    return typeof K;
  }
};
seen.push(g.n());
const h = class K {
  static same(): boolean {
    return K === h;
  }
};
seen.push(String(h.same()));
try {
  seen.push("outer " + typeof K);
} catch (e) {
  seen.push("outer " + (e instanceof ReferenceError));
}
class K {
  v: number = 3;
}
await 0;
seen.push("after " + new K().v);
export function report(): string {
  return seen.join(", ");
}
