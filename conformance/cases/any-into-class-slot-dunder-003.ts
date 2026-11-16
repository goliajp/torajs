// A user class whose name starts with a prefix the compiler also uses
// for the classes of class expressions (`__ClassExpr_`) is still an
// ordinary class: a binding annotated with it, initialized from an
// element of an array passed as `any`, holds whatever the element is,
// reads its fields and calls its methods by name, and the class keeps
// the name it was given while class expressions keep theirs.
const Named = class {};
console.log(JSON.stringify(Named.name), JSON.stringify((class {}).name));
class __ClassExpr_y {
  type: string;
  constructor(type: string) {
    this.type = type;
  }
  tag(): string {
    return "<" + this.type + ">";
  }
}
function joined(parts: __ClassExpr_y[]): string {
  let r = "";
  for (let i = 0; i < parts.length; i++) {
    const prev: __ClassExpr_y | null = i > 0 ? parts[i - 1] : null;
    r += prev === null ? "^" : prev.type + prev.tag();
    r += parts[i].type;
  }
  return r;
}
const parts: __ClassExpr_y[] = [
  new __ClassExpr_y("a"),
  new __ClassExpr_y("b"),
  new __ClassExpr_y("c"),
];
console.log(joined(parts));
const loose: any = parts;
console.log(joined(loose));
const shaped: any = [
  { type: "x", tag: () => "[x]" },
  { type: "y", tag: () => "[y]" },
];
console.log(joined(shaped));
const one: __ClassExpr_y = loose[0];
console.log(one.constructor.name, one.tag(), one instanceof __ClassExpr_y);
