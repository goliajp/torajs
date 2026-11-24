// Object.fromEntries over a Map whose object keys delete their own entry
// from toString: the key and the value read after it are still that
// entry's
class Box {
  x: number;
  s: string;
  constructor(x: number) {
    this.x = x;
    this.s = "box-" + x + "-" + "y".repeat(24);
  }
}
const keep: Box[] = [];
function churn(): void {
  for (let k = 0; k < 64; k++) keep.push(new Box(1000 + k));
}
const m = new Map<any, Box>();
class Key {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
  toString(): string {
    m.delete(this);
    churn();
    return this.name + "-" + this.name.length;
  }
}
for (let i = 0; i < 4; i++) m.set(new Key("key" + i + "-" + "w".repeat(20)), new Box(i));
const o: any = Object.fromEntries(m);
for (const k of Object.keys(o)) console.log(k, o[k].x, o[k].s.length);
console.log("size", m.size);
