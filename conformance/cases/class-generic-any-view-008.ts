// Fields whose type nests the argument (an array, a map) through a
// `Box<any>` view holding a `Box<number>` instance.
class Box<T> {
  v: T[] = [];
  m: Map<string, T> = new Map<string, T>();
  get(i: number): T { return this.v[i]; }
}
const n = new Box<number>();
n.v.push(1.5);
n.m.set("k", 2.5);
const y: Box<any> = n;
console.log(y.v[0], y.get(0), y.v.length, y.m.get("k"));
const a = new Box<any>();
a.v.push("s");
a.m.set("k", "t");
console.log(a.v[0], a.get(0), a.m.get("k"));
