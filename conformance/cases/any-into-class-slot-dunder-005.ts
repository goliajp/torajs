// A user class whose name starts with a prefix the compiler also uses
// for its inline interface declarations (`__InlIface`) is still an
// ordinary class: a binding annotated with it, initialized from an
// element of an array passed as `any`, holds whatever the element is,
// reads its fields and calls its methods by name, and the class keeps
// the name it was given while an object type literal still dispatches.
class __InlIface_w {
  type: string;
  constructor(type: string) {
    this.type = type;
  }
  tag(): string {
    return "<" + this.type + ">";
  }
}
function shown(s: { tag: () => string }): string {
  return s.tag();
}
console.log(shown(new __InlIface_w("i")));
function joined(parts: __InlIface_w[]): string {
  let r = "";
  for (let i = 0; i < parts.length; i++) {
    const prev: __InlIface_w | null = i > 0 ? parts[i - 1] : null;
    r += prev === null ? "^" : prev.type + prev.tag();
    r += parts[i].type;
  }
  return r;
}
const parts: __InlIface_w[] = [
  new __InlIface_w("a"),
  new __InlIface_w("b"),
  new __InlIface_w("c"),
];
console.log(joined(parts));
const loose: any = parts;
console.log(joined(loose));
const shaped: any = [
  { type: "x", tag: () => "[x]" },
  { type: "y", tag: () => "[y]" },
];
console.log(joined(shaped));
const one: __InlIface_w = loose[0];
console.log(one.constructor.name, one.tag(), one instanceof __InlIface_w);
