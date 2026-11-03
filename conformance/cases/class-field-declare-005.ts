// a `declare` field over an inherited optional field keeps the parent's
// slot: it reads undefined or the parent's initial value, and a write
// through the subclass reads back the same through the parent
class B {
  x?: number;
  y?: number = 4;
  z?: number | string = "s";
}
class D extends B {
  declare x: number;
  declare y: number;
  declare z: number;
  bump() {
    this.y = this.y + 1;
    this.x = 7;
    return this.y * 2;
  }
}
const d = new D();
console.log(d.x, d.y, d.z, Object.keys(d).join(","));
console.log(d.bump(), d.x, d.y);
const b: B = d;
console.log(b.x, b.y, typeof b.z);
const arr: B[] = [new B(), d];
for (const it of arr) console.log(it.x, it.y);
