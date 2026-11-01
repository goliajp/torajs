// A class whose fields are laid out in another order, held through an
// interface and cast to a class type, reads its own fields by name and
// runs its own methods.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  y = 20;
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
interface I {
  x: number;
  y: number;
  sum(): number;
}
const i: I = new P();
console.log("cast", (i as N).x, (i as N).y, (i as N).sum());
const k = i as N;
console.log("bound", k.x, k.y, k.sum());
const n: N = i;
console.log("assigned", n.x, n.y, n.sum());
