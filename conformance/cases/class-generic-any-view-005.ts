// The other readers of a `Box<any>` view holding a `Box<number>`:
// an optional chain, JSON, own-property walks, a getter.
class Box<T> {
  v: T;
  w: number = 5;
  constructor(v: T) { this.v = v; }
  get val(): T { return this.v; }
}
const n = new Box<number>(1.5);
const y: Box<any> = n;
console.log(Object.values(y).join(","), JSON.stringify(Object.entries(y)));
for (const k in y) console.log(k, (y as any)[k]);
const arr: Box<any>[] = [n];
console.log(JSON.stringify(y), JSON.stringify(arr), JSON.stringify({ b: y }));
const o: Box<any> | undefined = n;
console.log(o?.v, y.val, y.w);
const { v } = y;
const copy = { ...y };
console.log(v, copy.v);
const m = new Map<string, Box<any>>();
m.set("a", n);
console.log(m.get("a")!.v);
