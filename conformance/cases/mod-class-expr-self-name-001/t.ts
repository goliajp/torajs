// a class expression named K binds its own K around its bodies
// (§15.7.14 step 3): inside them K is that class, not the module's
// class K or the module's let K, whichever the module declares
const seen: string[] = [];
const h = class K {
  static same(): boolean {
    return K === h;
  }
};
const make = () =>
  class K {
    static tag(): string {
      return typeof K + " " + (K === made);
    }
  };
const made = make();
class K {
  v: number = 3;
}
seen.push("class " + h.same() + " " + made.tag() + " " + new K().v);
export function report(): string {
  return seen.join(", ");
}
