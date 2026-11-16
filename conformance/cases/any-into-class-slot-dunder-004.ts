// A user class whose name starts with a prefix the compiler also uses
// for the classes of object literals (`__ObjLit_`) is still an
// ordinary class: a binding annotated with it, initialized from an
// element of an array passed as `any`, holds whatever the element is,
// reads its fields and calls its methods by name, and the class keeps
// the name it was given while an object literal stays an `Object`.
const lit = {
  n: 1,
  get() {
    return this.n;
  },
};
console.log(lit.get(), lit.constructor.name);
class __ObjLit_z {
  type: string;
  constructor(type: string) {
    this.type = type;
  }
  tag(): string {
    return "<" + this.type + ">";
  }
}
function joined(parts: __ObjLit_z[]): string {
  let r = "";
  for (let i = 0; i < parts.length; i++) {
    const prev: __ObjLit_z | null = i > 0 ? parts[i - 1] : null;
    r += prev === null ? "^" : prev.type + prev.tag();
    r += parts[i].type;
  }
  return r;
}
const parts: __ObjLit_z[] = [new __ObjLit_z("a"), new __ObjLit_z("b"), new __ObjLit_z("c")];
console.log(joined(parts));
const loose: any = parts;
console.log(joined(loose));
const shaped: any = [
  { type: "x", tag: () => "[x]" },
  { type: "y", tag: () => "[y]" },
];
console.log(joined(shaped));
const one: __ObjLit_z = loose[0];
console.log(one.constructor.name, one.tag(), one instanceof __ObjLit_z);
