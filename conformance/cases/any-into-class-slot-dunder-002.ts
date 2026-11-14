// A user class whose name starts with a prefix the compiler also uses
// for its own generator classes (`__Gen_`) is still an ordinary class,
// next to a generator of the same suffix: a binding annotated with it,
// initialized from an element of an array passed as `any`, holds
// whatever the element is, reads its fields and calls its methods by
// name, and the class keeps the name it was given.
function* x(): Generator<number> {
  yield 1;
  yield 2;
}
console.log([...x()].join(","));
class __Gen_x {
  type: string;
  constructor(type: string) {
    this.type = type;
  }
  tag(): string {
    return "<" + this.type + ">";
  }
}
function joined(parts: __Gen_x[]): string {
  let r = "";
  for (let i = 0; i < parts.length; i++) {
    const prev: __Gen_x | null = i > 0 ? parts[i - 1] : null;
    r += prev === null ? "^" : prev.type + prev.tag();
    r += parts[i].type;
  }
  return r;
}
const parts: __Gen_x[] = [new __Gen_x("a"), new __Gen_x("b"), new __Gen_x("c")];
console.log(joined(parts));
const loose: any = parts;
console.log(joined(loose));
const shaped: any = [
  { type: "x", tag: () => "[x]" },
  { type: "y", tag: () => "[y]" },
];
console.log(joined(shaped));
const one: __Gen_x = loose[0];
console.log(one.constructor.name, one.tag(), one instanceof __Gen_x);
