// an expected type that names no type parameter of the class leaves it
// to its default; an object type names one through a member the
// instance shares
class Stack<T = number> {
  items: T[] = [];
  push(x: T) {
    this.items.push(x);
  }
}

interface Shape {
  items: unknown;
}
class Other {
  w = 1;
}

const o: object = new Stack();
console.log(o instanceof Stack);
const u: unknown = new Stack();
console.log(u instanceof Stack);

function mk(): Shape {
  const s = new Stack();
  s.push(4);
  return s;
}
console.log(mk().items);

function made(): Shape {
  return new Stack();
}
console.log(made().items);

const c = new Stack() as unknown as Other;
console.log(c instanceof Stack, c instanceof Other);

interface Holds {
  items: string[];
}
const h: Holds = new Stack();
h.items.push("abc");
console.log(h.items[0].length);

const b: { items: boolean[] } = new Stack();
b.items.push(true);
console.log(b.items[0] === true);

const n: { items: string[][] } | null = new Stack();
if (n !== null) {
  n.items.push(["x", "yz"]);
  console.log(n.items[0][1].length);
}

class Queue<T> {
  q: T[] = [];
}
function take(s: Queue<number> | Stack<string> | null): number {
  if (s instanceof Stack) {
    s.push("four");
    return s.items[0].length;
  }
  return -1;
}
console.log(take(new Stack()));

const w: Other | Stack<boolean> = new Stack();
if (w instanceof Stack) {
  w.push(false);
  console.log(w.items[0] === false);
}
