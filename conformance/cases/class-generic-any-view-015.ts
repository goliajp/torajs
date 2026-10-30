class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  count(...xs: number[]): string { return `${this.v}:${xs.length}:${xs.join("+")}`; }
  tail(k: number, ...xs: string[]): string { return `${this.v}:${k}:${xs.length}`; }
}
const n = new Box<number>(1.5);
const y: Box<any> = n;
console.log(n.count(1, 2, 3), y.count(4, 5), y.tail(1, "a", "b"));
const a = new Box<any>(2.5);
const w: Box<number> = a;
console.log(a.count(), w.count(7, 8, 9), w.tail(2, "c"));
