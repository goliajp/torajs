// `new C()` with no type arguments takes its type from the context
// before any default: an annotated variable, a return, an argument, a
// typed field, an assignment; without a context the default stands in
class Stack<T = number> {
  items: T[] = [];
  push(x: T) {
    this.items.push(x);
  }
}

const s: Stack<string> = new Stack();
s.push("a");
console.log(s.items[0].length);

function mk(): Stack<string> {
  return new Stack();
}
const r = mk();
r.push("ab");
console.log(r.items[0].length);

function take(t: Stack<string>): number {
  t.push("abc");
  return t.items[0].length;
}
console.log(take(new Stack()));

class Holder {
  s: Stack<string> = new Stack();
}
const h = new Holder();
h.s.push("abcd");
console.log(h.s.items[0].length);

let later: Stack<string>;
later = new Stack();
later.push("abcde");
console.log(later.items[0].length);

const plain = new Stack();
plain.push(6);
console.log(plain.items[0] + 1);
console.log(new Stack().items.length);
