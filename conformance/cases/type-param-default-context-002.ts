// an expected type that is a union or a base class still binds the
// type parameter before any default: one member of the union is the
// class, and a base class reads the heritage's arguments
class Stack<T = number> {
  items: T[] = [];
  push(x: T) {
    this.items.push(x);
  }
}
class Queue<T> {
  q: T[] = [];
}

const s: Stack<string> | Queue<string> = new Stack();
if (s instanceof Stack) {
  s.push("ab");
  console.log(s.items[0].length);
}

const n: Queue<number> | Stack<string> | null = new Stack();
if (n instanceof Stack) {
  n.push("abc");
  console.log(n.items[0].length);
}

class Base<T> {
  v!: T;
}
class D<T = number> extends Base<T> {}
const b: Base<string> = new D();
b.v = "abcd";
console.log(b.v.length);

class Mid<U> extends Base<U[]> {}
class E<T = number> extends Mid<T> {}
const m: Base<string[]> = new E();
m.v = ["x", "yz"];
console.log(m.v[1].length);

function wants(x: Base<boolean>): boolean {
  x.v = true;
  return x.v;
}
console.log(wants(new D()));

class Other {
  w = 1;
}
const o: object = new Stack();
console.log(o instanceof Stack);
const u: Stack<string> | Other = new Stack();
console.log(u instanceof Stack);
