// An object reached through `any` and bound to a binding annotated
// with a class keeps its shape: an object reached twice (a cycle, or one
// value under two names) is still one object, a getter answers through
// [[Get]] when it is read, and a JSON.parse result is held as it is,
// with a field of another type and no instance of the class, as in bun.

class Node {
  v: number;
  next: Node | null;
  constructor(v: number) {
    this.v = v;
    this.next = null;
  }
}

const o: any = JSON.parse('{"v":1,"next":null}');
o.next = o;
const n: Node = o;
console.log(n.v, n.next === n, n.next!.next === n, n instanceof Node);

class Pair {
  a: Node;
  b: Node;
  constructor(a: Node, b: Node) {
    this.a = a;
    this.b = b;
  }
}
const shared: any = { v: 2, next: null };
const pairSrc: any = { a: shared, b: shared };
const p: Pair = pairSrc;
console.log(p.a === p.b, p.a.v);

const g: any = {
  get v(): number {
    throw new RangeError("boom");
  },
  next: null,
};
try {
  const m: Node = g;
  console.log(m.v);
} catch (e) {
  console.log(e instanceof RangeError, (e as Error).message);
}

class Box {
  items: Box[];
  constructor() {
    this.items = [];
  }
}
const b: any = { items: [] };
b.items.push(b);
const bx: Box = b;
console.log(bx.items.length, bx.items[0] === bx);

class Bag {
  items: Node[];
  tag: string;
  constructor() {
    this.items = [];
    this.tag = "";
  }
}
try {
  const bag: Bag = JSON.parse('{"items":[{"v":1,"next":null}],"tag":5}');
  console.log(bag.tag);
} catch (e) {
  console.log(e instanceof TypeError);
}
