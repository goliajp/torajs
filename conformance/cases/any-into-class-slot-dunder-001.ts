// A class whose name starts with `__` is an ordinary class: a binding
// annotated with it, initialized from an element of an array passed as
// `any`, holds whatever the element is, and reads its members by name.
class __Part {
  type: string;
  constructor(type: string) {
    this.type = type;
  }
}
function joined(parts: __Part[]): string {
  let r = "";
  for (let i = 0; i < parts.length; i++) {
    const prev: __Part | null = i > 0 ? parts[i - 1] : null;
    r += prev === null ? "^" : prev.type;
    r += parts[i].type;
  }
  return r;
}
const parts: __Part[] = [new __Part("a"), new __Part("b"), new __Part("c")];
console.log(joined(parts));
const loose: any = parts;
console.log(joined(loose));
const shaped: any = [{ type: "x" }, { type: "y" }];
console.log(joined(shaped));
