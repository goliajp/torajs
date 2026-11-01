// A subclass that overrides [Symbol.iterator] and an accessor pair is
// iterated, read and written through its base class type with its own
// members.
class It {
  v: number;
  done = false;
  constructor(v: number) {
    this.v = v;
  }
  next(): { value: number; done: boolean } {
    if (this.done) return { value: 0, done: true };
    this.done = true;
    return { value: this.v, done: false };
  }
}
class N {
  x = 1;
  [Symbol.iterator](): It {
    return new It(this.x);
  }
  get total(): number {
    return this.x + 100;
  }
  set bump(a: number) {
    this.x = a + 100;
  }
}
class S extends N {
  [Symbol.iterator](): It {
    return new It(this.x + 50);
  }
  get total(): number {
    return this.x + 5;
  }
  set bump(a: number) {
    this.x = a + 5;
  }
}
const ns: N[] = [new N(), new S()];
for (const n of ns) {
  for (const v of n) console.log("iter", v);
  const before = n.total;
  n.bump = 1;
  console.log(before, n.x, n.total);
}
