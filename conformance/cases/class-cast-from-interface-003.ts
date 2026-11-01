// An object literal held through an interface and cast to a class type
// reads its own fields by name and runs its own methods.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + 100;
  }
}
interface I {
  y: number;
  x: number;
  sum(): number;
}
const i: I = {
  y: 30,
  x: 3,
  sum(): number {
    return this.x + 9;
  },
};
console.log("cast", (i as N).x, (i as N).y, (i as N).sum());
const k = i as N;
console.log("bound", k.x, k.y, k.sum());
