// a generic class with a default: `new C()`, an annotation without
// arguments, and a subclass extending it without arguments
class Stack<T = number> {
  items: T[] = [];
  push(x: T): void {
    this.items.push(x);
  }
  top(): T {
    return this.items[this.items.length - 1];
  }
}

const a: Stack = new Stack();
a.push(1);
a.push(2);
console.log(a.top() + 1, a.items.length);

const fresh = new Stack();
fresh.push(5);
console.log(fresh.top() + 1);

const b = new Stack<string>();
b.push("x");
console.log(b.top() + 1);

class NumStack extends Stack {
  sum(): number {
    let s = 0;
    for (const v of this.items) s += v;
    return s;
  }
}
const ns = new NumStack();
ns.push(3);
ns.push(4);
console.log(ns.sum(), ns.top() * 10);

class StrStack extends Stack<string> {
  joined(): string {
    return this.items.join("-");
  }
}
const ss = new StrStack();
ss.push("p");
ss.push("q");
console.log(ss.joined());

// two parameters, the second defaulting to the first
class Holder<K, V = K> {
  constructor(public k: K, public v: V) {}
  both(): string {
    return `${this.k}:${this.v}`;
  }
}
const h: Holder<number> = new Holder(1, 2);
console.log(h.both(), h.k + h.v);
