// An object literal stored at a class type, directly and through an
// interface, reads its own fields and runs its own method.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + 100;
  }
}
const n: N = { x: 3, y: 30, sum(): number { return this.x + 9; } };
console.log("lit", n.x, n.y, n.sum());
interface J {
  x: number;
  y: number;
  sum(): number;
}
const j: J = { x: 4, y: 40, sum(): number { return this.x + 7; } };
const m: N = j;
console.log("iface", m.x, m.y, m.sum());
