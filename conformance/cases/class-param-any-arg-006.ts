// An `any` argument into a class-typed parameter whose body stores the
// parameter into slots of that class: a field, an array element and a
// local, each read back. A subclass instance with more fields than the
// parameter's class takes the typed body, and the slots keep it whole:
// its own fields, its own method and `instanceof` answer as before the
// store; releasing the slots afterwards leaves the instance readable
// through the caller's reference.
class P {
  v: number;
  constructor(v: number) {
    this.v = v;
  }
  get(): number {
    return this.v;
  }
  tag(): string {
    return "P" + this.v;
  }
}
class Q extends P {
  w: number;
  name: string;
  list: number[];
  constructor(v: number, w: number, name: string) {
    super(v);
    this.w = w;
    this.name = name;
    this.list = [v, w];
  }
  get(): number {
    return this.v * 100 + this.w;
  }
  tag(): string {
    return "Q" + this.name + this.list.length;
  }
}
class Box {
  item: P;
  constructor(item: P) {
    this.item = item;
  }
}

const box = new Box(new P(0));
const shelf: P[] = [new P(0)];

function store(p: P): number {
  box.item = p;
  shelf[0] = p;
  shelf.push(p);
  const held: P = p;
  return box.item.get() + shelf[0].get() + shelf[shelf.length - 1].get() + held.get();
}

function described(p: P): string {
  box.item = p;
  const back = box.item;
  return back.tag() + " " + (back instanceof Q) + " " + (back instanceof P);
}

function fields(p: P): string {
  shelf[0] = p;
  const q = shelf[0] as any;
  return q.v + " " + q.w + " " + q.name + " " + JSON.stringify(q.list);
}

const qa: any = new Q(3, 4, "x");
const pa: any = new P(5);

console.log(store(qa), store(pa));
console.log(described(qa));
console.log(described(pa));
console.log(fields(qa));
console.log(fields(pa));

// drop every slot that held the subclass instance, then read it through
// the caller's own reference
box.item = new P(1);
shelf.length = 0;
console.log(qa.get(), qa.tag(), qa.list.join(","), shelf.length);

// many instances through the same slots
let s = 0;
for (let i = 0; i < 1000; i = i + 1) {
  const o: any = i % 2 === 0 ? new Q(i, 1, "n") : new P(i);
  s = s + store(o);
}
console.log(s, shelf.length);
