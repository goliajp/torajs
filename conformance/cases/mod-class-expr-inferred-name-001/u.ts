// an anonymous class expression takes the name of the binding it
// initializes as its `.name` (NamedEvaluation, §15.7.15), but its own
// scope binds no name (§15.7.14 step 3 binds only a name the class
// wrote): in its body that name is still the outer binding, so a read
// after the binding is reassigned sees the new value, and a static
// field initializer, which runs before the binding is assigned, reads
// a `var` as undefined
const seen: string[] = [];
let h: any = class {
  static f(): any {
    return h;
  }
};
const first = h;
h = 5;
seen.push(first.name + " " + first.f());
var w: any = class {
  static v: string = typeof w;
};
seen.push("static " + w.v + " " + w.name);
export function report(): string {
  return seen.join(", ");
}
