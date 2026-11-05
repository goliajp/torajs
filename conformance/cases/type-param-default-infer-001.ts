// `new C()` with no type arguments: a parameter the constructor's
// arguments and the expected type give no candidate takes its default,
// in every position; an expected type reaches an array literal's
// elements, a parameter default and the operand of `as`
class Stack<T = number> {
  items: T[] = [];
  push(x: T) {
    this.items.push(x);
  }
}

const a = [new Stack()];
a[0].push(1);
console.log(a[0].items[0] + 1);

function g() {
  return new Stack();
}
const gs = g();
gs.push(2);
console.log(gs.items[0] + 1);

const flag = process.argv.length > 0;
const t = flag ? new Stack() : null;
if (t) {
  t.push(3);
  console.log(t.items[0] + 1);
}

const o = { s: new Stack() };
o.s.push(4);
console.log(o.s.items[0] + 1);

function h<U>(x: U): U {
  return x;
}
const hs = h(new Stack());
hs.push(5);
console.log(hs.items[0] + 1);

const xs: Stack<string>[] = [new Stack()];
xs[0].push("ab");
console.log(xs[0].items[0].length);

function p(s: Stack<string> = new Stack()): number {
  s.push("abc");
  return s.items[0].length;
}
console.log(p());

const c = new Stack() as Stack<string>;
c.push("abcd");
console.log(c.items[0].length);

const typed: { s: Stack<string> } = { s: new Stack() };
typed.s.push("abcde");
console.log(typed.s.items[0].length);

class C<T = number> {
  v: T | undefined;
  constructor(x?: T) {
    this.v = x;
  }
}
const cc = new C();
console.log(cc.v === undefined);
cc.v = 6;
console.log((cc.v ?? 0) + 1);
