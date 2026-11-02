// A generic base and a concrete override that both read argument
// values, with calls writing more and fewer arguments than declared.
class Box<T> {
  put(v: T, w?: T) {
    let s = "box " + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s;
  }
}
class NumBox extends Box<number> {
  put(v: number, w?: number) {
    let s = "num " + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += " " + arguments[i];
    return s;
  }
}
const bs: Box<number>[] = [new Box<number>(), new NumBox()];
for (const b of bs) {
  console.log(b.put(1, 2, 3, 4));
  console.log(b.put(1));
  console.log(b.put(1, 2));
}
const sb = new Box<string>();
console.log(sb.put("a", "b", "c"));
console.log(sb.put("a"));
