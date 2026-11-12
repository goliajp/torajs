// a base-class method reached through a subclass instance writes its
// private array and object fields through the receiver-polymorphic
// body; the base class's typed reads of those fields then see the
// written values, also once a defineProperty somewhere in the program
// puts every field read behind the redefinition guard
class Box {
  n: number;
  constructor(n: number) {
    this.n = n;
  }
}
class A {
  #names: string[];
  #box: Box;
  constructor(s: string) {
    this.#names = [];
    this.#box = new Box(0);
    this.#read(s);
  }
  #read(s: string): void {
    const names: string[] = [];
    const seqs: string[] = s.split("&");
    for (let i = 0; i < seqs.length; i++) {
      names.push(String(seqs[i]));
    }
    this.#names = names;
    this.#box = new Box(seqs.length);
  }
  get first(): string {
    return this.#names[0];
  }
  get count(): number {
    return this.#box.n;
  }
  *[Symbol.iterator]() {
    for (let i = 0; i < this.#names.length; i++) {
      yield this.#names[i];
    }
  }
}
const proto: any = A.prototype;
const own = proto[Symbol.iterator];
Object.defineProperty(proto, Symbol.iterator, {
  get() {
    return own;
  },
  configurable: true,
});
class Sub extends A {}
function list(x: any): string {
  const out: string[] = [];
  for (const v of x) {
    out.push(String(v));
  }
  return out.join(",");
}
console.log(list(new A("a&b")));
const s = new Sub("c&d&e");
console.log(list(s), s.first, s.count);
const t: any = new Sub("f");
console.log(list(t), t.first, t.count);
try {
  own.call({}).next();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
