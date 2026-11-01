// An instance of another class added to a Set of a class type runs
// the body of the class it was made from.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
console.log("own", new N().sum());
const s = new Set<N>();
s.add(new P());
for (const v of s) console.log("set", v.sum());
